# Server, pipeline e rilascio in produzione {#servidor-produccion lead="Lo stesso motore che compone pagine nel browser gira identico su Node, Bun, Deno e pipeline di integrazione continua. Prima di portare l’integrazione davanti a utenti reali, conviene padroneggiare l’esecuzione lato server e cinque fronti chiave di produzione." summary="Esecuzione in Node con Skia, immagini annotate, CI/CD, prestazioni, memoria, CSP e diagnosi"}

:index{term="integrazione!server e CSP"}Un’integrazione editoriale finisce di rado sullo schermo del browser. Prima o poi la tua piattaforma dovrà generare miniature con segni di revisione da inviare via e-mail, compilare PDF notturni per un intero catalogo, bloccare un rilascio se un capitolo presenta un errore di contrasto oppure servire libri corposi a migliaia di lettori su dispositivi con memoria ridotta.

In quest’ultimo capitolo chiudiamo il cerchio tecnico: vediamo prima come eseguire Postext su server e in integrazione continua con risultati identici al visualizzatore web, e passiamo poi in rassegna la lista completa di controllo per la produzione su velocità, gestione della memoria, policy CSP, accessibilità e diagnosi pratica dei casi reali in esercizio.

## Postext fuori dal browser: Node e CLI

Come riassume la :ref{id="dev-server-prod"}, disponi di due strade complementari per automatizzare Postext sul server, entrambe capaci di riprodurre esattamente gli stessi a capo e numeri di pagina del visualizzatore web:

- **Librerie in Node, Bun o Deno.** I pacchetti principali (`postext`, `postext/annotate`, `postext-pdf`, `postext-epub`, `postext/word` e `postext-idml`) girano su server non appena fornisci una tela `OffscreenCanvas` compatibile. È la scelta ideale quando uno script legge commenti dal database per disegnare bozze annotate o esportazioni su misura.
- **La riga di comando (`postext`) e i suoi SDK.** L’eseguibile autonomo racchiude motore, tutti gli esportatori, Skia e i font predefiniti. Supporta output strutturato `--json` e offre wrapper ufficiali per Python (`pip install postext`) e Rust (`cargo add postext`).

### Configurare Node con `@napi-rs/canvas`

Per misurare i glifi fuori dal browser basta registrare `@napi-rs/canvas` (basato su Skia, lo stesso motore grafico della CLI) prima del primo `buildDocument()`. Cura quattro dettagli decisivi perché le misure coincidano al millesimo con il browser:

1. **Isola i font di sistema.** Avvia il processo con la variabile `DISABLE_SYSTEM_FONTS_LOAD=1` attiva prima di importare il modulo. Così Skia misurerà soltanto con i font registrati tramite `GlobalFonts.register()`, evitando a capo diversi tra server.
2. **Decomprimi WOFF2 in SFNT.** Skia legge file TrueType e OpenType; se i font di un pacchetto `.postext` sono in `.woff2`, estraili prima tramite `decompressWoff2()` di `postext-pdf`.
3. **Congela le feature OpenType per gli stili di cifre.** Poiché Skia non applica feature dinamicamente, genera la variante con `freezeFontFeatures()` e registrala sotto il suo nome virtuale.
4. **Registra le immagini e disegna su canvas esplicito.** Decodifica ogni immagine con `loadImage()`, registrala tramite `registerResourceImage()` e disegna sul tuo canvas con `renderPageToCanvas()`.

:::callout{type="syntax" title="Avvio riproducibile in Node con Skia"}
```js
import {
  createCanvas, Path2D,
  DOMMatrix, ImageData,
} from '@napi-rs/canvas';

globalThis.OffscreenCanvas = class {
  constructor(w, h) {
    return createCanvas(
      Math.max(1, Math.ceil(w)),
      Math.max(1, Math.ceil(h)),
    );
  }
};
globalThis.Path2D ??= Path2D;
globalThis.DOMMatrix ??= DOMMatrix;
globalThis.ImageData ??= ImageData;
```
:::

### Immagini annotate, report e validazione in CI/CD

Caricato il libro in Node, generare bozze annotate ripete lo stesso flusso del browser: risolvi ogni ancora con `resolveAnchor()`, calcoli le forme con `layoutAnnotations()`, disegni ciascuna pagina con `renderPageToCanvas()` e tracci le marcature con `paintAnnotations()` prima di salvare ogni PNG. Se possiedi già pagine pulite in cache, sovrapponi `annotationsSvg()` in un report HTML — oppure unisci i PNG annotati con `pdf-lib` per consegnare un PDF di revisione.

In integrazione continua, il comando `postext check --strict --json` funge da cancello di qualità: restituisce pagina e intervallo di ciascun avviso e blocca la build in caso di errori di contrasto, sbordi o cornici sovrapposte. Per ricomporre capitoli lavorati in parallelo, `postext join` (o `joinBundleFiles()`) genera un unico pacchetto ordinato.

## Budget di prestazioni e architettura fluida

I benchmark automatici del repository in Chrome su Apple M4 consentono di dimensionare l’architettura su cifre concrete, raccolte nella :ref{id="dev-perf-budgets"}. Un capitolo di ventisette pagine ridisegna un foglio modificato in **1,1 ms** ed elabora `setDocument()` in **0,7 ms**, mentre la composizione completa in worker scala con la lunghezza del capitolo (20 ms su 5 pagine; 83–110 ms su 39).

Queste misure si traducono in cinque regole pratiche decisive in produzione:

- **Impagina un solo capitolo alla volta.** Passando `continuation` e `outline` del libro mantieni numeri e rimandi senza ricomporre tutta l’opera né aggiungere una passata d’indice dopo ogni tasto.
- **Sposta la composizione in un Web Worker.** Usa `createLayoutWorker()` con una `tapesKey` stabile per capitolo e riutilizza lo stesso riferimento di `config` tra un render e l’altro per evitarne la rielaborazione.
- **Evita animazioni continue durante la digitazione.** Un ciclo `requestAnimationFrame` o un’animazione CSS costante induce Chrome a trattenere i messaggi del worker fino al fotogramma seguente, quadruplicando la latenza di Invio.
- **Aggiorna il DOM su `layout`, non su `change`.** Modificare nodi in `change` sottrae tra 5 e 10 ms a tasto; farlo in `layout` coincide con il fotogramma di disegno senza costo extra.
- **Abilita WebAssembly nella tua CSP.** Senza `'wasm-unsafe-eval'`, Knuth–Plass ripiega sulla versione TypeScript: il risultato visivo è identico, ma impiega circa il 15 % in più.

## Memoria sotto controllo su ogni dispositivo

Il visualizzatore tiene disegnate solo le pagine visibili più `2 * overscan` pagine adiacenti. Ogni foglio attivo impiega due canvas a risoluzione fisica (`devicePixelRatio`) da quattro byte per pixel: una pagina da 800 × 1130 px su schermo 2× occupa circa 29 MB, e sei pagine (`overscan: 2`) si aggirano sui 170 MB — crescendo col quadrato dello zoom. Così un volume di seicento pagine consuma quanto un capitolo di sei. Su dispositivi con poca RAM adotta quattro accorgimenti:

1. **Regola `overscan` e `maxZoom`:** abbassare `overscan` a `1` o `0` (anche a caldo con `setOptions()`) e limitare `maxZoom` (di default `8`) previene picchi di memoria allo zoom.
2. **Libera le immagini alla chiusura.** Cambiando libro svuota la cache condivisa delle immagini (tetto 256 MB) con `clearResourceImages()` o `unregisterResourceImage()` e revoca ogni URL creato con `bundleImageUrl()`.
3. **Distruggi le istanze all’uscita:** invoca sempre `viewer.destroy()` e `worker.dispose()` allo smontaggio.
4. **Tutela i server con poca RAM:** per volumi molto lunghi in Node usa la CLI oppure elabora capitolo per capitolo.

## Sicurezza, Markdown esterno e policy CSP

Quando utenti esterni caricano o modificano capitoli in Markdown, Postext garantisce quattro protezioni di fabbrica: l’HTML incorporato (`<script>`, `<img onerror>`) viene stampato come testo letterale senza esecuzione; le immagini Markdown via URL remoto sono ignorate perché vengono disegnate solo risorse registrate per `fileId`; sono ammessi solo link relativi e schemi sicuri (`http:`, `https:`, `mailto:`, `tel:`, `ftp:`), mai `javascript:`; infine `openBundle()` blocca i percorsi che tentano di evadere dallo ZIP (*path traversal*).

Dal tuo lato, limita la CPU su input esterni: valida le proprietà consentite negli oggetti `config`, poni un tetto alla dimensione dei capitoli, impagina sempre in un worker e passa un `AbortSignal` in `signal` per interrompere compilazioni lente.

Quanto alla **Content Security Policy (CSP)**, il visualizzatore inserisce un solo `<style>` iniziale e imposta i testi accessibili con `textContent`. Se la tua policy blocca gli stili inline, passa il tuo `nonce` oppure disattiva l’iniezione (`injectStyles: false`) servendo il foglio statico `postext-viewer/styles.css`. La :ref{id="dev-csp-rules"} riassume le direttive necessarie.

## Accessibilità, versioni e diagnosi rapida

Il visualizzatore nasce pronto per screen reader e tastiera: annuncia ogni numero di pagina e ogni annotazione come pulsante focalizzabile nell’ordine di tabulazione, adatta le frecce a scrittura RTL e verticale e traduce tutte le etichette tramite `labels`. La tua applicazione completa l’insieme assicurando un contrasto adeguato sui colori personalizzati di marca e messaggi chiari per eventuali note ambigue, spostate o rimaste orfane dopo una revisione del manoscritto.

Sul fronte delle **versioni**, i pacchetti `postext` e `postext-viewer` avanzano insieme in *semantic versioning* e `migrateConfig()` aggiorna configurazioni datate secondo `CONFIG_VERSION`. Se un catalogo pubblicato deve preservare senza scarti la propria paginazione storica aggiornando le dipendenze, blocca entrambe le versioni esatte e inserisci test end-to-end in Chrome (`e2e/keys.mjs`) nella CI. Verificare tempi reali e schermate di riferimento sui tuoi capitoli scongiura regressioni silenziose di prestazioni o paginazione prima di ogni rilascio in produzione o aggiornamento maggiore.

:::callout{type="concept" title="Diagnosi rapida dei problemi ricorrenti"}
- **Visualizzatore vuoto di altezza zero:** manca un’altezza esplicita sul contenitore (o `min-height: 0` in Flex/Grid).
- **Immagini come rettangoli grigi:** manca `registerResourceImage()` prima del disegno, oppure nel bundle esistono due copie di `postext`.
- **A capo diversi al ricaricamento o in Node:** font non caricati prima di impaginare (`prepareFonts` / `worker.prepareFonts`), oppure manca `DISABLE_SYSTEM_FONTS_LOAD=1`.
- **Ancore spostate dopo il salvataggio:** il backend ha alterato i fine riga o normalizzato Unicode dopo la loro creazione.
:::

## Il Ricettario interattivo per sviluppatori

Su **postext.dev/it/cookbook** trovi una raccolta di ricette brevi ed eseguibili su CodePen pensate per collaudare ogni tassello separatamente prima di integrarlo nel tuo prodotto: visualizzatore completo, canvas proprio senza viewer, selezione tradotta in intervalli UTF-16, marcature di correzione su pagine latine, RTL e verticali, livelli SVG sopra immagini statiche, risoluzione delle ancore dopo una revisione, evidenziatore con taccuino di lettura e modifica dal vivo con uno o due cursori simultanei.

Ogni ricetta mostra il codice completo in JavaScript o TypeScript senza dipendenze nascoste, mentre il riferimento dettagliato di ogni opzione, metodo ed evento vive su **postext.dev/it/docs/integration**.

### La tua checklist per andare in produzione

Prima di aprire l’integrazione agli utenti reali, verifica quattro traguardi essenziali: accertati di condividere un’unica istanza di `postext` tra applicazione e visualizzatore, conferma che i font vengano precaricati prima della misura sia nel browser sia nel worker (o in Node con `DISABLE_SYSTEM_FONTS_LOAD=1`), collauda la policy CSP con `nonce` o CSS statico e misura il consumo reale di memoria sul dispositivo più modesto dei tuoi lettori.

Con questa quinta parte completi l’intero percorso dentro Postext: dal mestiere tipografico e dalle pagine composte fino all’integrazione in applicazioni web, server e pipeline di pubblicazione. L’intero ecosistema — codice sorgente, documentazione, ricettario su CodePen e questa stessa guida — vive con licenza aperta MIT su **postext.dev** e **github.com/drnachio/postext**.

:::paragraphs{style="signature"}
Progetto Postext · postext.dev · Licenza MIT
:::
