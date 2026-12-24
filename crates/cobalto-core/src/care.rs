//! Guide di cura del PC: cose che nessun programma può fare al posto tuo (polvere, pasta termica, ciabatta…) e
//! come abitudini quotidiane. Ogni guida dice QUANDO farla, COME, e SE aiuta davvero, con quanta evidenza.
//!
//! Regole (coperte da test): nessuna promessa di prestazioni o di durata garantita; dove una cosa è una regola pratica e
//! non un dato, lo dice; dichiara sempre che cosa Cobalto può misurare e che cosa no.

use serde::Serialize;

#[derive(Serialize, Clone, Debug)]
#[cfg_attr(test, derive(ts_rs::TS), ts(rename = "CareGuide"))]
pub struct Guide {
    pub id: &'static str,
    pub title: &'static str,
    /// Una frase: di cosa si tratta.
    pub summary: &'static str,
    pub when: &'static str,
    pub how: &'static [&'static str],
    /// Aiuta davvero? Onesto, con i limiti.
    pub helps: &'static str,
    /// "solida" (fisica o prove solide) | "ragionevole" (pratica comune dei produttori) | "limitata" (regola pratica, dipende)
    #[cfg_attr(test, ts(type = "\"solida\" | \"ragionevole\" | \"limitata\""))]
    pub evidence: &'static str,
    /// Cosa può e cosa non può fare Cobalto per questa cosa.
    pub cobalto: &'static str,
    /// Pagina di Cobalto collegata, se c'è.
    pub link_page: Option<&'static str>,
    /// Promemoria di «Manutenzione» collegato, se c'è.
    pub reminder: Option<&'static str>,
    pub laptop_only: bool,
}

pub const PAGES: [&str; 7] = ["trends", "tidy", "integrity", "maintenance", "diagnosis", "storage", "updates"];

pub const GUIDES: [Guide; 8] = [
    Guide {
        id: "dust",
        title: "Ventole e filtri dalla polvere",
        summary: "La polvere ostruisce filtri e dissipatori: l'aria passa peggio e il PC si scalda di più.",
        when: "Non c'è una scadenza uguale per tutti: dipende da casa tua. Un'occhiata ogni 6 mesi di solito basta; ogni 3–4 se hai animali, tappeti o fumi in casa. Per un portatile, quando le ventole diventano rumorose o sente caldo sotto sforzo.",
        how: &[
            "Spegni il PC e stacca il cavo di alimentazione (nei portatili, se la batteria si toglie, toglila).",
            "Lava i filtri antipolvere con acqua e lasciali asciugare del tutto prima di rimetterli.",
            "Con una bomboletta d'aria compressa soffia a brevi colpi sui dissipatori e sulle ventole, tenendo ferma la ventola con uno stuzzicadenti: se gira libera troppo forte può rovinarsi.",
            "Evita l'aspirapolvere comune sui componenti (può creare elettricità statica).",
            "Nei portatili ancora in garanzia non aprire lo chassis: pulisci solo le griglie, o falla fare da un centro assistenza.",
        ],
        helps: "Sì, se la polvere c'è davvero: le temperature scendono e le ventole si calmano. In un PC già pulito non cambia nulla. Non allunga la vita del PC in modo misurabile da sola, ma il caldo costante è uno dei fattori che la accorciano.",
        evidence: "ragionevole",
        cobalto: "Cobalto misura la temperatura a riposo nel tempo e ti dice se sta salendo, ma non sa distinguere la polvere da una stanza più calda. Non può pulire al posto tuo.",
        link_page: Some("trends"),
        reminder: Some("dust"),
        laptop_only: false,
    },
    Guide {
        id: "paste",
        title: "Pasta termica",
        summary: "È la pasta tra processore e dissipatore: con gli anni può seccarsi e trasmettere peggio il calore.",
        when: "Non a scadenza fissa. Valutala solo se, dopo aver tolto la polvere, il processore resta molto caldo anche con poco lavoro, e il PC ha diversi anni (come regola pratica, più di 3–5). Le paste moderne di qualità durano spesso molto di più.",
        how: &[
            "Prima di tutto togli la polvere e controlla che le ventole girino: è la causa più comune.",
            "Se in garanzia, non smontare il dissipatore: chiedi al centro assistenza.",
            "Se lo fai da solo: PC spento e scollegato, togli il dissipatore, pulisci la vecchia pasta con alcol isopropilico e un panno che non lasci pelucchi, metti una goccia piccola (come un chicco di riso) di pasta nuova e rimonta con il serraggio a croce.",
            "Nei portatili l'operazione è più delicata: se non l'hai mai fatto, è meglio un tecnico.",
        ],
        helps: "Solo se la pasta si è davvero seccata: allora le temperature del processore possono scendere di diversi gradi. Su un PC giovane o con temperature normali non cambia nulla e il rischio di danneggiare qualcosa è più grande del vantaggio.",
        evidence: "limitata",
        cobalto: "Cobalto mostra le temperature a riposo e sotto sforzo nel tempo, utile per capire se serve. Non può dire che la pasta è secca: lo si vede solo aprendo il PC.",
        link_page: Some("trends"),
        reminder: Some("paste"),
        laptop_only: false,
    },
    Guide {
        id: "battery",
        title: "Cura della batteria",
        summary: "Le batterie dei portatili si consumano con i cicli di carica, il caldo e il tempo passato al 100%.",
        when: "È un'abitudine, non un'operazione: vale ogni giorno. Controlla la salute della batteria ogni tre mesi circa.",
        how: &[
            "Evita di tenerla sempre al 100% o sempre vicina allo 0%: la zona comoda è fra il 20% e l'80%.",
            "Tienila lontana dal caldo: non lasciare il portatile al sole o in auto, e non usarlo su coperte o cuscini che bloccano le prese d'aria.",
            "Molti produttori (Lenovo, ASUS, Dell, HP e altri) offrono un «limite di carica» all'80% nel BIOS o in un'app propria: se il portatile sta quasi sempre alla presa, attivalo.",
            "Se la capacità è scesa molto, la sostituzione è la soluzione: una batteria nuova di solito costa poco rispetto a un portatile nuovo.",
        ],
        helps: "Rallenta l'invecchiamento, non lo ferma: le batterie agli ioni di litio perdono capacità comunque. L'effetto preciso cambia da batteria a batteria; caldo e carica piena prolungata sono i fattori noti.",
        evidence: "ragionevole",
        cobalto: "Cobalto legge la capacità attuale rispetto a quella di progetto e i cicli, se Windows li dichiara, e ne mostra l'andamento. Non può impostare il limite di carica: dipende dal produttore.",
        link_page: Some("trends"),
        reminder: Some("battery"),
        laptop_only: true,
    },
    Guide {
        id: "surge",
        title: "Ciabatta con protezione e gruppo di continuità",
        summary: "Gli sbalzi di tensione e gli spegnimenti bruschi possono danneggiare alimentatore, dischi e file.",
        when: "Una volta, e poi ricontrolla ogni tanto. Sostituiscila se la spia di protezione si spegne o dopo uno sbalzo forte, per esempio un temporale vicino.",
        how: &[
            "Usa una ciabatta con vera protezione da sovratensioni: sull'etichetta devono comparire una capacità in joule e una spia «protezione attiva». Una semplice multipresa non protegge.",
            "La protezione si consuma ad ogni sbalzo assorbito: i produttori suggeriscono di sostituirla dopo qualche anno, perché non c'è un modo semplice per sapere quanto le resta.",
            "Se nella tua zona la corrente salta spesso, un gruppo di continuità (UPS) per il PC fisso evita gli spegnimenti bruschi e dà il tempo di salvare e spegnere.",
            "Durante un temporale forte, se non stai lavorando, puoi staccare la spina: nessuna ciabatta protegge da un fulmine diretto.",
        ],
        helps: "Protegge da sbalzi e microinterruzioni, non da tutto. Dove la rete è stabile il rischio è basso, ma la ciabatta buona costa poco rispetto a ciò che protegge.",
        evidence: "ragionevole",
        cobalto: "Cobalto non può misurare la tensione della presa. Può solo mostrarti se Windows ha registrato spegnimenti improvvisi (in «Diagnosi»), che possono avere molte cause, anche questa.",
        link_page: Some("diagnosis"),
        reminder: None,
        laptop_only: false,
    },
    Guide {
        id: "airflow",
        title: "Posizione e aria",
        summary: "Il PC ha bisogno di aria libera ai lati e dietro per scaricare il calore.",
        when: "Una volta, e da riguardare d'estate.",
        how: &[
            "Lascia qualche centimetro liberi davanti alle prese d'aria e dietro: non incassarlo in un mobile chiuso.",
            "Il portatile va su una superficie rigida e piana: non sul letto, sul divano o sulle gambe per lunghi periodi. Un supporto che lo alza di qualche centimetro aiuta.",
            "Tieni il PC fisso lontano da termosifoni e dal sole diretto.",
            "Sistema i cavi in modo che non blocchino il flusso d'aria interno.",
        ],
        helps: "Sì: la temperatura dell'ambiente e il flusso d'aria sono il fattore più semplice da cambiare, e non costano nulla.",
        evidence: "solida",
        cobalto: "Cobalto misura le temperature sotto sforzo e a riposo e le segue nel tempo. Non misura la temperatura della stanza: in estate qualche grado in più è normale.",
        link_page: Some("trends"),
        reminder: None,
        laptop_only: false,
    },
    Guide {
        id: "backup",
        title: "Copie dei dati",
        summary: "Dischi e SSD si guastano anche senza avvisare: una copia è l'unica protezione vera per foto e documenti.",
        when: "Subito la prima volta, poi in modo automatico. Se un disco mostra problemi, la copia diventa urgente.",
        how: &[
            "Regola 3-2-1: tre copie dei dati importanti, su due supporti diversi, una delle quali fuori casa (un servizio online o un disco a casa di un familiare).",
            "Windows ha «Cronologia file» e OneDrive; molti servizi e dischi esterni hanno un backup automatico: scegli uno e verifica ogni tanto di riuscire a recuperare un file.",
            "Un backup che non hai mai provato a ripristinare non è ancora un backup.",
        ],
        helps: "Non allunga la vita del PC, ma è ciò che ti salva quando qualcosa si rompe. È la cosa più utile di tutta questa lista se hai dati che non vuoi perdere.",
        evidence: "solida",
        cobalto: "Cobalto non fa copie dei tuoi file. Ti avvisa se il disco dichiara problemi o se l'usura sale in fretta, e ti ricorda di farla tramite «Manutenzione».",
        link_page: Some("trends"),
        reminder: Some("backup"),
        laptop_only: false,
    },
    Guide {
        id: "disks",
        title: "Dischi: spazio libero, niente deframmentazione sugli SSD",
        summary: "Un disco quasi pieno rallenta e Windows ha bisogno di spazio libero per lavorare.",
        when: "Controllalo ogni tanto, e quando Windows segnala poco spazio.",
        how: &[
            "Tieni libero almeno il 10–15% del disco di Windows.",
            "Non deframmentare gli SSD: Windows li ottimizza da solo con il comando TRIM e la deframmentazione li consuma inutilmente.",
            "Non servono «ottimizzatori» o «pulitori di registro»: non rendono il PC più veloce e a volte rompono qualcosa.",
            "Per liberare spazio senza rischi: svuota il Cestino, togli i programmi che non usi più e sposta foto e video su un altro disco.",
        ],
        helps: "Lo spazio libero sì: un SSD molto pieno può rallentare, e Windows usa lo spazio libero per file temporanei e aggiornamenti. Il resto (ottimizzatori, deframmentazione degli SSD) non aiuta e non serve.",
        evidence: "ragionevole",
        cobalto: "Cobalto segue lo spazio libero e l'usura dei dischi nel tempo e ti porta a «Fai spazio» per trovare file grandi e doppioni. Non fa «ottimizzazioni» del disco, perché non servirebbero.",
        link_page: Some("tidy"),
        reminder: None,
        laptop_only: false,
    },
    Guide {
        id: "shutdown",
        title: "Spegnere e aggiornare bene",
        summary: "Gli spegnimenti bruschi e gli aggiornamenti interrotti sono una causa frequente di file di sistema rovinati.",
        when: "Sempre: a ogni spegnimento e a ogni aggiornamento.",
        how: &[
            "Usa «Arresta il sistema»: non staccare la spina e non tenere premuto il pulsante di accensione, se non come ultima risorsa quando il PC è bloccato.",
            "Lascia finire gli aggiornamenti di Windows quando richiedono il riavvio, senza interromperli.",
            "Se Windows si comporta in modo strano dopo uno spegnimento brusco, lancia «Controlli di Windows» in Cobalto: è in sola lettura e ti dice se ci sono file di sistema da riparare.",
        ],
        helps: "Sì: evita file di sistema danneggiati e controlli del disco all'avvio. È gratis e non richiede strumenti.",
        evidence: "ragionevole",
        cobalto: "Cobalto può controllare se i file di sistema e l'immagine di Windows risultano integri, in sola lettura. Non ripara nulla da solo: la riparazione parte solo dopo la tua conferma, e non può prevedere guasti futuri.",
        link_page: Some("integrity"),
        reminder: None,
        laptop_only: false,
    },
];

/// Le guide visibili: quelle solo per portatili si nascondono su un desktop sicuro.
pub fn visible(has_battery: Option<bool>) -> Vec<&'static Guide> {
    GUIDES.iter().filter(|g| !g.laptop_only || has_battery != Some(false)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_guide_is_complete_and_honest() {
        let mut ids = std::collections::HashSet::new();
        for g in GUIDES.iter() {
            assert!(ids.insert(g.id), "id doppio {}", g.id);
            for (name, t) in [("summary", g.summary), ("when", g.when), ("helps", g.helps), ("cobalto", g.cobalto), ("title", g.title)] {
                assert!(t.trim().len() >= 12, "{}: {name} troppo corto", g.id);
            }
            assert!(g.how.len() >= 3, "{}: servono almeno tre passi", g.id);
            assert!(["solida", "ragionevole", "limitata"].contains(&g.evidence), "{}", g.id);
            if let Some(p) = g.link_page {
                assert!(PAGES.contains(&p), "{}: pagina {p} sconosciuta", g.id);
            }
            if let Some(r) = g.reminder {
                assert!(crate::maintenance::is_known(r), "{}: promemoria {r} sconosciuto", g.id);
            }
        }
    }

    #[test]
    fn no_guide_promises_performance_or_certainty() {
        let banned = ["fps", "garantit", "sicuramente", "miracol", "raddoppia", "come nuovo", "velocizza", "+20%", "per sempre"];
        for g in GUIDES.iter() {
            let all = format!("{} {} {} {} {} {}", g.title, g.summary, g.when, g.how.join(" "), g.helps, g.cobalto).to_lowercase();
            for b in banned {
                assert!(!all.contains(b), "{}: contiene «{b}»", g.id);
            }
        }
    }

    #[test]
    fn every_guide_says_what_cobalto_cannot_do_or_measure() {
        // Ogni guida dichiara un limite di Cobalto («non può», «non misura», «non fa»…).
        for g in GUIDES.iter() {
            let c = g.cobalto.to_lowercase();
            assert!(c.contains("non "), "{}", g.id);
        }
    }

    #[test]
    fn weak_evidence_is_declared_where_it_is_a_rule_of_thumb() {
        let paste = GUIDES.iter().find(|g| g.id == "paste").unwrap();
        assert_eq!(paste.evidence, "limitata");
        assert!(paste.when.contains("regola pratica"));
        // Le guide con un promemoria sono tutte nelle voci di Manutenzione.
        for g in GUIDES.iter().filter(|g| g.reminder.is_some()) {
            assert!(crate::maintenance::ITEMS.iter().any(|i| Some(i.0) == g.reminder));
        }
    }

    #[test]
    fn battery_guide_is_hidden_on_desktops() {
        assert!(visible(Some(false)).iter().all(|g| g.id != "battery"));
        assert!(visible(Some(true)).iter().any(|g| g.id == "battery"));
        assert!(visible(None).iter().any(|g| g.id == "battery"));
    }
}
