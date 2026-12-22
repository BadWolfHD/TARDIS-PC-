/** Aiuto di ogni pagina («?» in alto) e schermate del tutorial. Testi scritti dal comportamento reale del programma:
 *  se una funzione cambia, cambia anche qui. Nessuna promessa di risultati (FPS, durata dei componenti). */

export interface HelpItem { label: string; text: string }
export interface HelpPage { title: string; intro: string; items: HelpItem[]; notes?: string[] }

const ASK = "Nessuna modifica parte senza la tua conferma.";

export const HELP: Record<string, HelpPage> = {
  dashboard: {
    title: "Home",
    intro: "Cobalto ti dice in una frase come sta il PC e ti propone una sola cosa da fare.",
    items: [
      { label: "Controlla il PC", text: "Rilegge hardware, dischi e impostazioni e cerca cosa si può sistemare. Ogni passo si spunta solo quando è davvero finito; se uno non riesce, lo dice. Non cambia nulla nel sistema." },
      { label: "La frase e i punti", text: "Dice quante cose ci sono da sistemare e mostra le prime tre. Se è tutto a posto, lo dice." },
      { label: "Sistema tutto", text: "Compare quando ci sono interventi sicuri e annullabili. Mostra l'elenco, chiede conferma, crea un punto di ripristino e li applica uno alla volta, dicendo l'esito di ognuno." },
      { label: "I quattro anelli", text: "Velocità, Spazio, Protezione e Componenti: il voto vero di ogni categoria. Se mancano misure l'anello resta vuoto con «—», mai un numero inventato. Toccane uno per aprire la sua pagina." },
      { label: "Fammi vedere", text: "Apre tutto quello che Cobalto ha visto: perché il PC laggia, cosa non va con le soluzioni, cosa va bene, voto per categoria, dischi e programmi più attivi." },
      { label: "Prossima cosa", text: "La prossima cosa utile: una manutenzione in scadenza, il disco quasi pieno, aggiornamenti o un riavvio in attesa. Compare solo se c'è." },
      { label: "Questo mese", text: "Spazio liberato e interventi applicati da Cobalto in questo mese, contati sui risultati veri." },
      { label: "Adesso", text: "CPU, RAM, scheda video e temperatura dal vivo. Toccala per il Monitoraggio. Cosa vedere lo scegli con «Personalizza»." },
      { label: "Aggiorna dati", text: "Rilegge le misure del PC. Non cambia nulla nel sistema." },
      { label: "Salva analisi", text: "Salva una fotografia dello stato attuale nello storico, solo su questo PC." },
    ],
  },
  diagnosis: {
    title: "Diagnosi",
    intro: "Cerca la causa dei lag e la divide in tre domande. Ogni risposta si basa su prove misurate; se un dato manca, lo dice invece di indovinare.",
    items: [
      { label: "Guasto o usura?", text: "Controlla stato e usura dei dischi, errori hardware e arresti anomali di Windows." },
      { label: "Limite della potenza?", text: "Si può dire solo dopo una partita registrata di almeno 2 minuti: se scheda video, processore o RAM sono al massimo." },
      { label: "Si può sistemare?", text: "Temperature, driver, programmi in background, spazio libero e piano di alimentazione." },
      { label: "Cosa fare", text: "Soluzioni concrete: Subito, Manutenzione o Hardware. «Vedi le prove» mostra la misura da cui nasce. «(da verificare)» vuol dire indizio, non prova." },
      { label: "Registra una partita", text: "Apre «Prestazioni di gioco»: misura carico e temperature mentre giochi, e gli FPS se PresentMon è incluso (spesso servono i diritti di amministratore). Registra soltanto, non cambia nulla." },
      { label: "I tuoi componenti", text: "Età indicativa ricavata dal nome del modello." },
    ],
    notes: ["Cobalto non prevede mai quando un componente si romperà: mostra solo i segni di usura di oggi."],
  },
  games: {
    title: "Giochi",
    intro: "Ottimizza un gioco per questo PC e, se non ti piace, torna a com'era prima.",
    items: [
      { label: "Locandina di un gioco", text: "Apre la pagina del gioco." },
      { label: "Aggiungi gioco", text: "Per i giochi che Cobalto non trova: scrivi il nome e scegli la cartella. Cobalto cerca da solo in Steam, Epic Games e Riot." },
      { label: "Per giocare meglio", text: "Scorciatoie a NVIDIA, Prestazioni di gioco (misura una partita) e League of Legends." },
    ],
    notes: ["Ottimizza un gioco per questo PC e, se non ti piace, torna com'era prima."],
  },
  game: {
    title: "Pagina del gioco",
    intro: "Qui scegli come vuoi giocare e Cobalto calcola le impostazioni adatte a questo PC, spiegando il motivo di ogni valore.",
    items: [
      { label: "Più fluidità / Bilanciato / Più qualità", text: "L'obiettivo da cui partono i valori proposti." },
      { label: "Ottimizza per questo PC", text: "Apre una finestra che mostra cosa cambierebbe. Scegli le parti e conferma: prima di scrivere, Cobalto salva com'era. Non tocca il driver NVIDIA: le due voci da cambiare le trovi nella scheda NVIDIA. Il gioco deve essere chiuso." },
      { label: "Ripristina com'era prima", text: "Riporta il gioco allo stato precedente alla prima modifica di Cobalto: file e scheda video di Windows. Se dopo avevi cambiato qualcosa, ne salva prima una copia." },
      { label: "Pulizia", text: "Elimina log, rapporti di crash e cache di questo gioco. Salvataggi, configurazioni, mod, profili e screenshot non vengono toccati. La pulizia non si annulla." },
      { label: "Tecnologie NVIDIA", text: "Dice se la tua scheda e il gioco supportano DLSS, Reflex e simili, con la fonte. Un'assenza non prova che il gioco non le abbia." },
      { label: "Driver NVIDIA", text: "Le due voci del driver (gestione dell'alimentazione, bassa latenza) da cambiare a mano nell'app NVIDIA, con il percorso. Cobalto non scrive nel driver. «Apri app NVIDIA» compare solo se Cobalto trova l'app e la apre solo se lo chiedi." },
    ],
    notes: ["Le voci che Cobalto non scrive (o i giochi di cui non riconosce i file) si impostano a mano con gli stessi valori del calcolo.", "«Scheda video preferita» dice a Windows di usare la scheda più potente per questo gioco: serve nei portatili con due schede.", "Nessuna promessa di FPS: le impostazioni sono un punto di partenza, e il ripristino resta sempre disponibile.", ASK],
  },
  nvidia: {
    title: "NVIDIA",
    intro: "Cosa può fare la tua scheda e quali giochi la sfruttano. Tutto in sola lettura.",
    items: [
      { label: "Tecnologie", text: "DLSS Super Resolution, DLAA, Ray Reconstruction, Frame Generation, Multi Frame Generation e Reflex, con i requisiti ufficiali NVIDIA." },
      { label: "Cerca nei tuoi giochi", text: "Cerca nelle cartelle dei giochi le librerie DLSS e Reflex e ne legge la versione. Non sostituisce e non modifica nessun file." },
      { label: "Controlla i driver", text: "Apre «Driver & Windows»: l'elenco dei driver installati, in sola lettura." },
      { label: "Ottimizza un gioco", text: "Porta alla lista dei giochi: le impostazioni si applicano dalla pagina del gioco." },
    ],
  },
  diagnosisGaming: {
    title: "Prestazioni di gioco",
    intro: "Misura una partita vera e trova cosa la rallenta.",
    items: [
      { label: "Modalità gioco", text: "Ti mostra prima cosa chiuderebbe (spuntato solo ciò che si chiude senza pensieri) e se può alzare il piano energetico. La chiusura è forzata. «Termina» rimette il piano com'era; i programmi chiusi non si riaprono da soli." },
      { label: "Avvia registrazione", text: "Scegli il gioco e parti. Cobalto misura carico, temperature e, se PresentMon è incluso, gli FPS. Non modifica nulla." },
      { label: "Termina e analizza", text: "Chiude la registrazione e mostra i risultati. Per la Diagnosi sul limite della potenza servono almeno 2 minuti di gioco." },
      { label: "Confronta le 2 selezionate", text: "Mette a fianco due partite, per esempio prima e dopo una modifica." },
    ],
    notes: ["I giochi si cercano in Steam, Epic Games e Riot. GOG non è ancora supportato.", "«In esecuzione ora» elenca overlay, registratori, launcher, chat, sincronizzazioni e software delle periferiche.", "Misura gli FPS reali durante una partita e trova cosa la rallenta.", "Se PresentMon non è incluso o non parte, Cobalto lo scrive e registra solo carico e temperature."],
  },
  lol: {
    title: "League of Legends",
    intro: "Controlla il gioco e ti guida a ripararlo, un passo alla volta.",
    items: [
      { label: "Controlli", text: "Installazione, file e impostazioni grafiche vengono soltanto letti, mai modificati." },
      { label: "Registra una partita", text: "Misura una partita e la analizza." },
      { label: "Log vecchi", text: "L'eliminazione dei log più vecchi di 14 giorni chiede conferma e non si annulla." },
    ],
    notes: ["I cali a metà partita che ti costringono a reinstallare hanno cause diverse: Cobalto le distingue invece di indovinare. Il passo consigliato è evidenziato.", "Trova la causa dei cali di FPS e ripara dal passo meno invasivo. Non reinstalla mai da solo."],
  },
  pc: {
    title: "Il mio PC",
    intro: "Com'è fatto il computer e come sta, dal vivo e nel tempo.",
    items: [
      { label: "Hardware", text: "Cosa c'è dentro il PC." },
      { label: "Monitoraggio", text: "Uso e temperature dal vivo." },
      { label: "Archiviazione", text: "Dischi e pulizia profonda di Windows." },
      { label: "Aggiornamenti", text: "BIOS, driver, processore e Windows: dove sei e dove cercare." },
      { label: "Nel tempo", text: "Temperature, dischi e batteria: come cambiano." },
    ],
  },
  tools: {
    title: "Strumenti",
    intro: "Quello che puoi fare per tenere il PC in forma. Ogni intervento chiede la tua conferma.",
    items: [
      { label: "Ottimizzazione", text: "Interventi sicuri uno alla volta, ciascuno ripristinabile." },
      { label: "Fai spazio", text: "File grandi, doppioni e programmi pesanti." },
      { label: "Manutenzione", text: "Promemoria per pulizia, pasta termica e copie di sicurezza." },
      { label: "Controlli di Windows", text: "File di sistema e disco, in sola lettura." },
      { label: "Report", text: "Rapporto sulla salute del PC da stampare o salvare." },
    ],
  },
  hardware: {
    title: "Hardware",
    intro: "L'inventario del PC letto da Windows. Un dato che Windows non dà resta vuoto e viene dichiarato, non inventato.",
    items: [
      { label: "Alimentatore", text: "Non si può leggere via software: modello e potenza li scrivi tu e «Salva» li tiene sul PC." },
      { label: "Memoria RAM", text: "Mostra i moduli, gli slot occupati e la capacità massima, quando Windows li espone." },
    ],
    notes: ["Quello che Windows non espone è indicato come «non disponibile»: l'app non lo indovina.", "Questa pagina è solo lettura, tranne il salvataggio dell'alimentatore."],
  },
  monitor: {
    title: "Monitoraggio",
    intro: "Misure dal vivo. Un dato assente resta vuoto: non viene disegnato come zero.",
    items: [
      { label: "5 min / 15 min / 1 ora", text: "La finestra di tempo dei grafici." },
      { label: "Chiudi…", text: "Chiude un programma dopo la tua conferma, e solo se non è di sistema o di sicurezza: quelli risultano «protetto» e Cobalto non li chiude mai." },
      { label: "Sensori attivi", text: "Dice da dove arrivano i dati. Per le temperature più complete servono i diritti di amministratore." },
    ],
    notes: ["I programmi sono raggruppati per nome.", "Un dato assente resta vuoto: non viene disegnato come zero."],
  },
  storage: {
    title: "Archiviazione",
    intro: "Dischi, spazio occupato e pulizia profonda di Windows.",
    items: [
      { label: "Panoramica", text: "Stato e spazio dei dischi, e cosa occupa più spazio." },
      { label: "Pulizia profonda", text: "Elenca file temporanei, cache e simili con la dimensione reale. Spunta le voci e «Pulisci selezionati…» chiede conferma." },
      { label: "Elimina ora", text: "Cancella davvero quei file e non passano dal Cestino: l'operazione non si annulla. Documenti, immagini, download e salvataggi non vengono toccati. Puoi chiedere un punto di ripristino di Windows prima." },
      { label: "Ricalcola", text: "Rifà la misura delle dimensioni." },
    ],
  },
  optimizer: {
    title: "Ottimizzazione",
    intro: "Interventi sicuri, uno alla volta. Ognuno parte solo con la tua conferma.",
    items: [
      { label: "Disattiva…", text: "Toglie un programma dall'avvio automatico. Non lo disinstalla." },
      { label: "Metti in manuale…", text: "Porta un servizio di terze parti da «automatico» a «manuale». I servizi di Windows non vengono mai toccati." },
      { label: "Ripristina…", text: "Riporta un intervento allo stato di prima, rileggendo quello attuale e riscrivendo solo ciò che Cobalto aveva cambiato." },
      { label: "Ricontrolla", text: "Rilegge la situazione." },
    ],
    notes: ["I servizi di Windows non vengono mai toccati. Nella scheda Servizi compaiono solo servizi di terze parti avviati automaticamente, e l'unico intervento possibile è portarli da «automatico» a «manuale» (si ripristina dalla Cronologia). Richiede amministratore.", "Le voci di sistema, sicurezza e driver non vengono mai proposte.", "Cobalto non rimuove programmi: per disinstallare si usa «App installate» di Windows.", "Ogni intervento si può annullare e parte solo con la tua conferma.", "I programmi installati sono solo elencati: per disinstallare si usa «App installate» di Windows."],
  },
  updates: {
    title: "Aggiornamenti",
    intro: "Dove sono BIOS, processore, scheda video, chipset, audio, rete e Windows. Cobalto non scarica driver dai siti dei produttori e non aggiorna mai il BIOS; gli aggiornamenti di Windows Update si installano solo dalla guida «Come risolvere», su tua scelta.",
    items: [
      { label: "Controlla ora", text: "Rilegge i driver installati: solo lettura." },
      { label: "Cerca su Windows Update", text: "Chiede a Windows se ci sono aggiornamenti. Non li installa." },
      { label: "Apri la pagina ufficiale del tuo modello", text: "Apre nel browser il sito del produttore del tuo PC o della tua scheda. Scarichi e installi tu, solo da lì." },
      { label: "Prima di aggiornare il BIOS", text: "Promemoria: un aggiornamento interrotto può rendere il PC inutilizzabile. Aggiornalo solo se serve." },
      { label: "Ho controllato oggi", text: "Segna la data in Manutenzione, per il promemoria." },
    ],
    notes: ["Qui Cobalto legge e indica: non scarica nulla.", "Il processore non ha un «driver»: si mostra solo la revisione del microcode, come informazione."],
  },
  maintenance: {
    title: "Manutenzione",
    intro: "Segna quando fai pulizia, pasta termica, copia di sicurezza e aggiornamenti: Cobalto ti ricorda il resto. Le date le scrivi tu e restano solo su questo PC.",
    items: [
      { label: "Fatto oggi", text: "Segna la voce come fatta oggi." },
      { label: "Un'altra data", text: "Per una cosa fatta in passato. Non si accettano date future." },
      { label: "Cancella la data", text: "Torna a «mai fatto»: senza una data Cobalto non ti manda promemoria." },
      { label: "Come si fa", text: "Consigli generali scritti a mano, non dipendono dalle misure del tuo PC." },
      { label: "Guide di cura", text: "Per ogni cosa che nessun programma può fare (polvere, pasta termica, batteria, ciabatta, copie dei dati…) dicono quando farla, come, e se aiuta davvero, con quanta certezza. Dichiarano anche cosa Cobalto può misurare e cosa no." },
    ],
    notes: ["Le date che segni restano solo su questo PC.", "I tempi (3, 6 e 12 mesi) sono scelte di Cobalto, non misure: regolati in base all'ambiente e all'uso."],
  },
  trends: {
    title: "Nel tempo",
    intro: "Come cambiano nel tempo le temperature, l'usura dei dischi, lo spazio libero, la batteria e il tempo di avvio. Cobalto registra le misure solo mentre è aperto, e restano su questo PC.",
    items: [
      { label: "A riposo e sotto sforzo", text: "Ogni dieci minuti Cobalto guarda se il PC era fermo o al lavoro e annota la temperatura (al massimo una misura all'ora). Solo la temperatura a riposo viene confrontata nel tempo." },
      { label: "Raccolgo dati", text: "Prima di due settimane di misure e di abbastanza punti, Cobalto non dà nessun giudizio: lo dice invece di tirare a indovinare." },
      { label: "Da guardare", text: "La temperatura a riposo è salita di almeno 6 gradi, l'usura di un disco sale in fretta, la batteria è consumata o l'avvio è rallentato. Non è un guasto e non è una previsione: è un invito a controllare." },
      { label: "Stanza e stagione", text: "Cobalto non misura la temperatura della stanza: in estate qualche grado in più è normale." },
      { label: "Cancella lo storico", text: "Svuota tutte le misure registrate. Chiede conferma e non si annulla." },
    ],
    notes: ["La prima temperatura a riposo arriva dopo dieci minuti con il PC fermo e Cobalto aperto; usura dei dischi e spazio libero dopo il primo controllo.", "Cobalto registra solo mentre è aperto, e le misure restano su questo PC.", "Le soglie (6 gradi, due settimane, fasce della batteria) sono scelte di Cobalto, non misure."],
  },
  integrity: {
    title: "Controlli di Windows",
    intro: "Chiede a Windows se i suoi file e il disco di sistema risultano a posto. I controlli sono in sola lettura: non cambiano nulla.",
    items: [
      { label: "Controllo rapido e completo", text: "Chiedono a Windows lo stato dei suoi componenti. Il rapido dura meno di un minuto; il completo da 5 a 15 minuti." },
      { label: "File di sistema (SFC)", text: "Windows confronta i suoi file con le copie originali. Cobalto mostra il messaggio di Windows così com'è." },
      { label: "Errori del disco", text: "Controllo del file system senza correggere. Se trova errori, la correzione la fa Windows al riavvio; Cobalto non la lancia." },
      { label: "Ripara…", text: "Compare solo se un controllo ha trovato qualcosa da riparare. Chiede la tua conferma, può durare a lungo e per i componenti serve internet." },
      { label: "Memoria RAM", text: "Apre lo strumento di Windows: per controllare la RAM serve riavviare il PC, e Windows lo chiede prima." },
    ],
    notes: ["In sola lettura: chiede a Windows se i suoi file e il disco di sistema risultano a posto, senza cambiare nulla.", "Servono i diritti di amministratore: senza, Cobalto lo dice e non fa nulla.", ASK],
  },
  tidy: {
    title: "Fai spazio",
    intro: "Trova file grandi dimenticati, file identici e programmi pesanti. Cerca solo nelle tue cartelle personali e non cancella nulla da solo.",
    items: [
      { label: "Cerca", text: "Legge Download, Scrivania, Documenti, Immagini, Video e Musica. Può durare un minuto. Non apre i file «solo online» di OneDrive, per non scaricarli." },
      { label: "File grandi", text: "File da 100 MB in su in Download e Scrivania, con la data dell'ultima modifica. Una data vecchia non vuol dire che il file non serva: decidi tu." },
      { label: "File doppi", text: "Copie identiche byte per byte. Di ogni gruppo ne resta sempre almeno una." },
      { label: "Sposta nel Cestino", text: "Nulla è preselezionato. I file vanno nel Cestino, non vengono eliminati per sempre: lo spazio si libera quando lo svuoti." },
      { label: "Programmi pesanti", text: "I programmi che occupano più spazio. Windows non dice quanto li usi, quindi Cobalto non dice quali siano inutili. «Apri App e funzionalità» ti porta a Windows per disinstallare." },
      { label: "Pesi nascosti", text: "Windows.old e il file di ibernazione: se ci sono, ne dice il peso e come liberarli. Cobalto non li tocca." },
    ],
    notes: ["Cobalto cerca solo nelle tue cartelle personali e non cancella nulla da solo.", ASK],
  },
  drivers: {
    title: "Driver & Windows",
    intro: "Elenco completo dei driver installati e di Windows Update. Solo lettura.",
    items: [
      { label: "Fonti ufficiali", text: "Link ai siti dei produttori. Da qui Cobalto non scarica né installa nulla." },
      { label: "Dispositivi con errori", text: "Elenca ciò che Windows segnala come non funzionante." },
    ],
    notes: ["La ricerca contatta Microsoft solo quando premi il pulsante e non scarica nulla. Scarica i driver solo da Windows Update o dal sito del produttore del tuo PC: Cobalto apre solo domini ufficiali.", "Questa pagina è solo lettura."],
  },
  report: {
    title: "Report",
    intro: "Rapporto sulla salute del PC, da stampare o salvare.",
    items: [
      { label: "Rigenera", text: "Rifà il rapporto con i dati di adesso." },
      { label: "Salva come pagina web", text: "Salva il rapporto in un file sul PC." },
      { label: "Stampa o salva come PDF", text: "Apre la stampa di Windows: scegli «Salva come PDF» per un file." },
    ],
  },
  learn: {
    title: "Spiegazioni",
    intro: "Cosa significa ogni valore, in parole semplici.",
    items: [
      { label: "Elenco a sinistra", text: "Scegli un argomento per leggere la spiegazione." },
      { label: "Suggerimenti «?»", text: "L'interruttore in alto mostra o nasconde i piccoli «?» accanto ai valori nelle altre pagine." },
    ],
  },
  settings: {
    title: "Impostazioni",
    intro: "Aspetto, icona e avvisi, punteggio, dispositivi, sensori e privacy.",
    items: [
      { label: "Generale", text: "Tema chiaro, scuro o come Windows, colore, animazioni vivaci o sobrie (valgono anche per tutorial e avvio), suggerimenti «?», tutorial e dove stanno i dati." },
      { label: "Icona e avvisi", text: "Icona vicino all'orologio, avvisi di Windows (al massimo uno a settimana, mai mentre giochi), controllo settimanale e indicatore in gioco con l'angolo dello schermo e la scorciatoia Ctrl+Shift+O (spenta di base)." },
      { label: "Punteggio", text: "Pesi e soglie del voto di salute. Puoi tornare ai valori predefiniti." },
      { label: "Dispositivi", text: "Importa il pacchetto .cobalto di un altro PC per guardarlo qui in sola lettura." },
      { label: "Sensori", text: "Stato delle fonti di temperatura e dei sensori avanzati." },
      { label: "Privacy e trasparenza", text: "Registro di tutto ciò che Cobalto esegue e rapporto di diagnostica copiabile, senza nome utente né nome del PC. Cobalto non invia nulla in rete da solo." },
    ],
    notes: ["Ogni PC ha un nome e un identificativo propri. Cobalto non usa un server: per vedere un altro PC esporti un pacchetto da quel computer e lo importi qui (sola lettura, firmato con un'impronta per rilevare modifiche).", "Il rapporto per l'assistenza contiene versione, sistema, stato delle scansioni ed errori recenti; nome utente e nome del PC vengono oscurati. Non viene inviato da nessuna parte."],
  },
  default: {
    title: "Cobalto",
    intro: "Spiega cosa succede nel PC e cosa si può fare, senza modificare nulla senza la tua conferma.",
    items: [{ label: "Menu a sinistra", text: "Home, Giochi, Il mio PC, Strumenti e, in fondo, Impostazioni. La Diagnosi si apre dalla Home, le Spiegazioni dalle Impostazioni." }],
  },
};

/** Quale testo mostrare per la pagina corrente. `/games/<id>` usa la pagina del gioco; «Prestazioni di gioco» ha un testo suo. */
export function helpFor(page: string, param: string): HelpPage {
  if (page === "games" && param) return HELP.game;
  if (page === "gaming") return HELP.diagnosisGaming;
  if (page === "more") return HELP.tools; // vecchio indirizzo di «Altro»
  return HELP[page] ?? HELP.default;
}

/** Il giro del menu alla fine del tutorial: una luce su ogni voce vera della barra laterale, poche parole ciascuna. */
export const TOUR: { id: "dashboard" | "games" | "pc" | "tools"; word: string }[] = [
  { id: "dashboard", word: "Ti dico io" },
  { id: "games", word: "Giochi più fluidi" },
  { id: "pc", word: "Com'è fatto" },
  { id: "tools", word: "Sistema e pulisci" },
];
