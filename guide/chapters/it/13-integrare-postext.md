:::part{number="V" title="Integrazione e sviluppo" palette="band=#4a3b7c"}
13. Integrare Postext nella tua applicazione
14. Geometria, ancore, marcature e modifica in pagina
15. Server, pipeline e rilascio in produzione
:::

# Integrare Postext nella tua applicazione {#integracion lead="Postext non è soltanto un editor visivo o uno strumento da terminale: è un nucleo modulare in TypeScript progettato per incorporare vere pagine di libro dentro CMS editoriali, applicazioni di lettura, piattaforme didattiche e flussi di pubblicazione." summary="Modello Markdown e UTF-16, pacchetti e ingressi, caricamento libri, Web Worker e postext-viewer"}

:index{term="integrazione!architettura e visualizzatore"}Fin qui abbiamo usato Postext come autori, grafici o tecnici di prestampa. Molti team di prodotto, però, costruiscono applicazioni editoriali proprie sopra il motore: un gestionale in cui autori e correttori rivedono bozze dal vivo, una biblioteca digitale in cui ogni lettore sottolinea passi e conserva le proprie note tra una revisione e l’altra, oppure una piattaforma didattica che compone libri interattivi direttamente dal database aziendale.

Questa quinta parte è scritta per chi sviluppa tali sistemi. Nei prossimi tre capitoli vedremo come si incastrano i pacchetti ufficiali, come caricare libri e font senza bloccare l’interfaccia, come tradurre ogni clic in posizioni esatte del testo e come andare in produzione con solide garanzie di prestazioni, memoria e sicurezza fin dal primo giorno, senza sorprese al crescere del traffico.

## Due famiglie di prodotto e un confine nitido

Sebbene le applicazioni costruite su Postext siano molto varie, quasi tutte rientrano in uno di questi due scenari:

- **Sistemi editoriali e di revisione.** Un CMS o una piattaforma di correzione bozze in cui più ruoli redigono, commentano e approvano volumi. Il team deve visualizzare pagine reali, selezionare una frase per lasciare un’osservazione o proporre una sostituzione interlineare e ritrovare quel commento dopo una riscrittura del capitolo.
- **Applicazioni di lettura e studio.** Un lettore digitale, un portale didattico o una biblioteca che presentano volumi già chiusi. I lettori alternano pagina singola e doppia pagina, evidenziano passi a colori, tengono un taccuino laterale di appunti e riprendono la lettura esattamente dove l’avevano lasciata.

Entrambi i profili condividono esattamente gli stessi pacchetti perché l’API traccia un confine di responsabilità deliberatamente netto, illustrato nella :ref{id="dev-integration-arch"}. **Postext si occupa di composizione tipografica, geometria e disegno; il tuo sistema mantiene il controllo assoluto sulla logica di dominio.**

Non troverai utenti, permessi, stati di approvazione né thread di commenti in alcun pacchetto ufficiale. La tua applicazione custodisce i propri record nel proprio database e li traduce in quattro primitive che il motore comprende: un **intervallo** del Markdown, un’**ancora** con contesto, un’**annotazione** visiva e una **modifica** testuale.

:::callout{type="concept" title="Due regole d’oro del modello di integrazione"}
**1. Il Markdown è la tua fonte di verità.** Ogni capitolo vive nel tuo storage insieme a configurazione, font e risorse. Ogni risposta del motore rimanda sempre a quel testo originale.

**2. Gli intervalli sono indici UTF-16 per capitolo.**:index{term="UTF-16, indici"} Un intervallo ha forma `{ start, end }` con `end` escluso, a partire da zero e includendo il *frontmatter*. Così `markdown.slice(start, end)` restituisce le parole esatte. Salva sempre l’identificativo del capitolo insieme a ogni intervallo.
:::

## Pacchetti, punti di ingresso e installazione

Il nucleo (`postext`) e il visualizzatore (`postext-viewer`) vengono pubblicati in sincronia su npm e su JSR (`@postext/postext` e `@postext/viewer`). Poiché il visualizzatore dichiara `postext` come peer dependency, conviene installarli insieme affinché l’applicazione condivida **un’unica istanza** del motore in memoria.

Questo dettaglio è decisivo: `postext` mantiene un registro di immagini decodificate, font e cache per istanza di modulo. Se un package manager duplica il motore sotto due percorsi diversi, il visualizzatore non vedrà le immagini registrate dal tuo codice. Con npm o Bun usa i pacchetti npm; Deno e pnpm risolvono una sola copia da JSR, mentre su *esm.sh* aggiungi `?deps=postext@<versione>` all’importazione del visualizzatore.

Ogni pacchetto espone diversi punti di ingresso per caricare solo lo stretto necessario, riepilogati nella :ref{id="dev-entrypoints"}.

:::callout{type="syntax" title="Avvio minimo con font e visualizzatore"}
```js
import { buildDocumentWithFonts }
  from 'postext';
import { createViewer }
  from 'postext-viewer';

const cfg = {
  page: {
    width: { value: 120, unit: 'mm' },
    height: { value: 170, unit: 'mm' },
  },
};
const doc = await buildDocumentWithFonts(
  { markdown },
  cfg,
);
const view = createViewer(el, {
  document: doc,
  markdown,
});
```
:::

## Caricare libri, font e immagini

:index{term="VDT (albero virtuale del documento)"}Tutte le interrogazioni geometriche, le marcature e il rendering partono dall’oggetto `VDTDocument` restituito da `buildDocument()`. È una funzione sincrona e tollerante agli errori: davanti a un rimando rotto o a un font mancante applica un ripiego e annota l’avviso in `doc.contentWarnings` con tipo, pagina e posizioni nel Markdown.

Se lavori con pacchetti `.postext`, il modulo `postext/bundle` semplifica l’intero ciclo. La chiamata `openBundle()` apre lo ZIP, applica `migrateConfig()` se proviene da una versione precedente e restituisce capitoli, configurazione, risorse, file e lingua. Poi `loadBundleFonts()` e `registerBundleImages()` preparano font e immagini, e `buildBundle()` impagina tutti i capitoli in sequenza. Nel senso inverso, `createBundle()` impacchetta i tuoi dati in un `.postext`.

### Font pronti prima della misura e immagini

In fase di impaginazione Postext misura ogni parola con le varianti tipografiche caricate in quell’istante; se un font è ancora in scaricamento, misurerà con un ripiego di sistema producendo a capo errati. Usa `prepareFonts()` con una funzione `resolve` — che scarica solo famiglie, pesi e blocchi `unicode-range` effettivamente usati — oppure `buildDocumentWithFonts()`, che prepara i font e ripete la composizione se scopre una variante mancante. Inoltre `onFontsChanged()` avvisa se una variante arriva più tardi.

Per le immagini bastano le dimensioni dichiarate durante la composizione, ma per disegnarle su canvas occorre registrare ciascun file tramite `registerResourceImage()` o `registerSvgImage()`. Se un’immagine termina il download dopo il primo disegno, basta invocare `viewer.repaint()`.

### Concatenare capitoli e impaginare in un Web Worker

:index{term="Web Worker"}In un libro esteso evita di ricomporre tutti i capitoli dopo ogni modifica: impagina solo il capitolo attivo passandogli lo stato `continuation` (pagine precedenti, parità e contatori) e l’`outline` del libro (titoli e indici). Così preserva numeri di pagina e rimandi senza pagare il costo dell’intera opera.

Perché l’interfaccia non subisca mai rallentamenti su capitoli lunghi, il modulo `postext/worker` offre `createLayoutWorker()`, che compone fuori dal thread principale con due ottimizzazioni decisive per volumi estesi:

- **Cache per `cacheKey`:** conserva gli ultimi otto capitoli impaginati per riaprire sezioni all’istante.
- **Nastri per `tapesKey`:** registra le misure per paragrafo e restituisce gli stessi riferimenti oggetto per le pagine invariate, velocizzando i ridisegni del visualizzatore.

Ricorda che un Web Worker non vede i font caricati nella pagina principale: trasferisci le varianti tramite `prepareFonts()` o `registerFonts()` del worker stesso. Le immagini servono solo in fase di disegno e non vanno mai inviate al worker.

:::callout{type="note" title="Non normalizzare il Markdown al volo"}
Tutti gli indici contano unità UTF-16 sulla stringa esatta passata al motore, compresi i ritorni `\r` e i caratteri fuori dal piano base (due posizioni). Se il backend altera i fine riga o applica normalizzazione Unicode al salvataggio, sposterà le ancore: normalizza una sola volta in importazione.
:::

## Il visualizzatore di pagine (`postext-viewer`)

:index{term="postext-viewer"}Il pacchetto `postext-viewer` monta una vista scorrevole e accessibile dentro qualunque contenitore HTML provvisto di altezza esplicita (come `height: 80vh`, oppure `flex: 1; min-height: 0` in Flex o Grid). Affinché un libro di seicento pagine consumi la stessa memoria di un breve capitolo, mantiene disegnate solo le pagine visibili più un margine `overscan` sopra e sotto (due di default), liberando i canvas appena escono dalla finestra.

Le opzioni principali si aggiornano a caldo con `setOptions()` senza ricreare il visualizzatore: `zoom` (`'fit-width'`, `'fit-page'` o numerico), `trim: true` (nasconde abbondanze e crocini conservando le coordinate), `spread: 'facing'` (doppie pagine affiancate secondo la rilegatura) e `labels` (etichette accessibili nella tua lingua).

Quando arriva una nuova versione, `setDocument()` confronta il documento pagina per pagina: i fogli invariati non sfarfallano né smontano livelli, mentre quelli modificati vengono disegnati su un canvas ausiliario e sostituiti senza muovere la vista.

### Eventi, livelli personalizzati e framework

Iscrivendoti con `viewer.on()` ricevi ogni interazione tradotta in intervalli Markdown. Distingui i due eventi di selezione: `selectionchange` viene emesso mentre l’utente trascina (ideale per abilitare pulsanti) e `select` una sola volta al rilascio del puntatore o al doppio clic (ideale per aprire un menu o modulo). Con `controlledSelection: true` o `preventDefault()` su `selectionrequest` puoi filtrare qualsiasi selezione. Altri eventi chiave sono `click`, `hover`, `annotationclick`, `pagechange`, `zoomchange` e `documentchange`.

Con `addLayer()` puoi sovrapporre a ogni pagina tracciati propri su canvas (`paint`) o nodi DOM (`mount` e `update`) che nascono e si smontano seguendo la finestra disegnata. Per React, `postext-viewer/react` offre `<PostextViewer>`, che sincronizza prop ed eventi senza ricostruire l’istanza; in Vue, Svelte o Angular basta montarlo sul nodo DOM e invocare `destroy()` allo smontaggio.

## Applicazioni di lettura e studio

Chi sviluppa un e-reader o una piattaforma di studio combina le stesse primitive in tre schemi diretti:

1. **Aggancio a parole intere.** Alla ricezione di `select`, estendi l’intervallo con `wordRangeAt()` — compatibile anche con cinese e giapponese — e filtra gli eventi con `source === 'api'` per evitare rimbalzi aggiornando la selezione.
2. **Barra fluttuante e taccuino.** Abbina `rangeRects()` e `pageToClient()` per porre una barra colori sul passo, aggiornandola su `scroll` e `zoomchange`. Nel pannello laterale, `revealAnnotation()` centra ogni nota e `pageLabel` offre il numero reale (inclusi i numeri romani).
3. **Segnalibro stabile.** In un’edizione fissa basta salvare `scrollPosition` (`pageIndex` e `fraction`). Se deve sopravvivere a edizioni corrette, abbina `caretNear()` a un’ancora vuota e recuperala con `revealOffset()`.

Se il tuo prodotto disegna già pagine proprie, il capitolo seguente entra nel dettaglio di geometria, ancore, marcature e modifica diretta.
