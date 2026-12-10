# Geometria, ancore, marcature e modifica in pagina {#geometria-edicion lead="Tradurre un intervallo del Markdown in pixel esatti sulla pagina — e percorrere il cammino inverso da un clic o da un tasto premuto — rende possibile sottolineare, commentare, conservare note tra revisioni e scrivere direttamente su un libro impaginato." summary="API geometrica, ancore resistenti alle revisioni, sette marcature editoriali e modifica diretta"}

:index{term="integrazione!geometria e ancore"}Una delle idee più potenti di Postext è che il motore non dimentica mai da dove proviene ogni lettera. Ogni riga del `VDTDocument` conserva il proprio legame esatto con gli indici UTF-16 del Markdown originale. Grazie a questa memoria, quattro moduli indipendenti e componibili — geometria, ancore, marcature e modifica — trasformano pagine statiche in superfici pienamente interattive, sia dentro `postext-viewer` sia sopra il tuo renderer personalizzato.

## Tradurre tra il Markdown e la pagina

Le sei funzioni principali di geometria sono esportate da `postext` e `postext/geometry`. Sono operazioni di sola lettura che non reimpaginano mai il documento ed eseguono esattamente lo stesso calcolo di posizione dei renderer canvas, HTML e PDF. Perciò funzionano senza codice speciale con testo giustificato, trattini di sillabazione, scrittura bidirezionale, pagine verticali, capilettera, cornici composte ruotate e balloon dei fumetti, come illustra la :ref{id="dev-geometry-anchors"}.

### Da un intervallo ai suoi riquadri: `rangeRects` e `caretRect`

La funzione `rangeRects()` restituisce un frammento `TextRect` per ogni segmento continuo di riga coperto dall’intervallo, ordinato per pagina e in ordine logico di lettura. Se la selezione attraversa un cambio di pagina o mescola arabo e italiano sulla stessa riga, ricevi solo i segmenti visivi reali. Ogni frammento fornisce:

- **`rect`:** il riquadro di contorno allineato agli assi della pagina, sufficiente per pagine orizzontali non ruotate.
- **`quad`:** i quattro vertici esatti del poligono lungo l’avanzamento della riga. Disegnare questo poligono assicura fedeltà in scrittura verticale, cornici ruotate e balloon inclinati.
- **`baseline` e `fontSize`:** il segmento esatto della linea di base (ideale per le sottolineature) e il corpo in pixel di quel tratto.

Per tracciare un cursore nel testo, `caretRect()` restituisce un segmento `CaretLine` (`from` e `to`) già orientato secondo la cornice o la scrittura. A un a capo automatico — o su un confine bidirezionale — lo stesso indice corrisponde a due punti: fine riga e inizio della seguente. La proprietà `affinity` (`'upstream'` o `'downstream'`) scioglie l’ambiguità indicando a quale lato si aggancia il cursore; salvarla con l’offset evita salti al ridisegno.

### Da un punto sulla pagina al testo: `caretAt`, `wordAt` e `blockAt`

Nel verso opposto, tre interrogazioni rispondono a diverse granularità a partire da coordinate `(x, y)` espresse in pixel della pagina:

- **`caretAt()`** individua il confine tra caratteri più vicino al clic, con `affinity` e `blockId`. Sui margini restituisce `null`; se preferisci ottenere sempre la fermata di testo più prossima anche cliccando fuori colonna, usa `caretNear()`.
- **`wordAt()`** espande quel punto fino a comprendere l’intera parola mediante `Intl.Segmenter` nella lingua del documento (inclusi cinese e giapponese), restando dentro il blocco ed escludendo delimitatori Markdown adiacenti come `**` o `_`.
- **`blockAt()`** restituisce l’intervallo completo del paragrafo o blocco colpito, anche se diviso tra due colonne o due pagine, risultando perfetto per commentare interi blocchi.

Queste interrogazioni tengono conto anche dei dettagli tipografici: un clic sulla metà sinistra o destra di un capolettera posiziona il cursore prima o dopo, la punteggiatura sporgente CJK si risolve dietro il segno e tra cornici sovrapposte prevale quella superiore.

:::callout{type="syntax" title="Evidenziare la parola cliccata su un canvas"}
```js
import { wordAt, rangeRects }
  from 'postext';

const r = canvas.getBoundingClientRect();
const sx = doc.pages[0].width / r.width;
const sy = doc.pages[0].height / r.height;
const x = (e.clientX - r.left) * sx;
const y = (e.clientY - r.top) * sy;

const w = wordAt(doc, 0, x, y, markdown);
if (w) {
  const boxes = rangeRects(doc, w);
  paintBoxes(ctx, boxes);
}
```
:::

### Fermate precise e libri multicapitolo

Tutte le interrogazioni condividono un criterio uniforme su dove il cursore può fermarsi: rispetta la crenatura reale lettera per lettera, copre l’intera altezza accanto a un capolettera, entra nei chip `:chip[…]`, percorre consegne e opzioni degli esercizi e ruota dentro fasce o balloon dei fumetti. Al contrario, celle di tabella, glosse *ruby* e numeri automatici degli esercizi non ammettono cursore.

Quando una pagina composta attinge contenuto da un altro capitolo, passa `ownChapter` e `chapter` nelle opzioni per distinguere a quale file Markdown appartiene ciascun intervallo. Inoltre `postext/geometry` espone primitive a basso livello come `moveCaret()` e `blockFrameMatrix()` se preferisci costruire un cursore personalizzato con frecce adattate a scrittura verticale o destra-sinistra.

## Ancore che sopravvivono alle revisioni

Un intervallo numerico `{ start, end }` regge solo finché nessuno cambia una virgola prima di quel punto. Appena l’autore aggiunge due righe all’inizio del capitolo, tutti i commenti successivi slittano e puntano alle parole sbagliate.

Il modulo `postext/annotate` risolve il problema con funzioni pure che operano direttamente sulle stringhe — senza DOM, senza canvas e con risultati identici su browser, worker e server. Invece di salvare coordinate nude, memorizza un’**ancora di testo** creata con `textAnchor()`. Questo leggero oggetto JSON conserva l’intervallo originale, le parole esatte e fino a 32 caratteri di contesto prima e dopo (`before` e `after`), sempre ritagliati senza spezzare coppie surrogate UTF-16. Supporta anche intervalli vuoti (`start === end`) per ancorare punti di inserimento o segnalibri.

:index{term="ancore di testo (resolveAnchor)"}Riaprendo il capitolo dopo una revisione esterna, invoca `resolveAnchor()`. La ricerca procede in modo deterministico dal criterio più stretto al più flessibile: verifica prima la posizione originale; se fallisce, cerca il testo con tutto il contesto; quindi dimezza progressivamente il contesto (16, 8 e 4 caratteri per lato) e, come ultimo tentativo per intervalli non vuoti, cerca il solo frammento. Non tira mai a indovinare in caso di parità: se al livello attivo esistono più corrispondenze, si ferma e consegna fino a 64 candidati. La :ref{id="dev-anchor-states"} riassume i quattro stati possibili e come gestirli nel flusso di revisione.

### Applicare modifiche controllate: `applyEdits` e `mapOffset`

Quando è la tua stessa applicazione a modificare il testo — per esempio accettando proposte di correzione — non occorre ricercare le altre ancore alla cieca. La funzione `applyEdits()` applica un elenco di modifiche non sovrapposte in una sola passata e restituisce il nuovo Markdown, tutte le ancore già riposizionate (con il flag `touched` se una modifica ha toccato il testo stesso dell’ancora) e una mappa `OffsetMap` serializzabile in JSON.

Con questa mappa, `mapOffset()` trasla qualunque altra posizione esterna — il cursore di un collega, una selezione attiva o il punto di lettura — alla nuova revisione scegliendo se un punto di inserimento resta `'before'` o `'after'` il testo aggiunto.

Nel database lo schema più pulito consiste nel conservare una tabella di revisioni di capitolo (`markdown` intatto ed `edit_map` opzionale) e legare ogni commento alla coppia capitolo-revisione insieme al JSON dell’ancora e al suo stato (`placed`, `touched`, `ambiguous` o `detached`), mantenendo piena tracciabilità di ogni revisione e dei suoi autori.

## Sette marcature editoriali pronte da disegnare

:index{term="marcature editoriali (layoutAnnotations)"}Risolte le ancore sul Markdown corrente, arriva il momento di disegnarle sulle pagine. La funzione `layoutAnnotations()` trasforma un elenco di annotazioni in forme vettoriali pronte da tracciare su canvas con `paintAnnotations()` o da sovrapporre in SVG tramite `annotationsSvg()`, oltre a riconoscere quale marcatura si trova sotto un clic con `annotationAt()`.

La :ref{id="dev-annotation-marks"} mostra l’aspetto reale dei sette tipi disponibili e la :ref{id="dev-mark-kinds"} ne elenca i campi. Ogni proporzione scala con il corpo tipografico del testo marcato per armonizzarsi con qualsiasi dimensione: il barrato attraversa il centro ottico delle minuscole, la sottolineatura segue la linea di base (o il lato destro in verticale) e i colori predefiniti garantiscono un contrasto minimo di 3:1 tanto su carta bianca quanto su fondo scuro.

Inoltre `layoutAnnotations()` risolve da sola le collisioni su ogni pagina: sposta avanti le targhette di sostituzioni o inserimenti che cadono sulla stessa riga e impila ordinatamente le bandierine delle note sul margine (`noteSide: 'nearest'`, `'start'` o `'end'`) così che non si sovrappongano mai né escano dal foglio.

Su pagine RTL e verticali le marcature seguono lo stesso flusso senza interventi extra: le bandierine passano al margine iniziale o finale e le targhette ruotano con la cornice. Puoi inoltre regolare `fontFamily`, `highlightOpacity` (0,35 di default), `paper` (per carta scura) e `pages` per limitare fogli specifici. Ricalcola `layoutAnnotations()` solo quando cambia il documento o le marcature, mai a ogni fotogramma.

Disegnando sul tuo canvas, traccia prima la pagina e poi le marcature sopra; come SVG sopra immagini, ogni marcatura porta `<g data-annotation="id" data-kind="…">` e `annotationAt()` identifica le marcature sotto qualsiasi clic.

:::callout{type="syntax" title="Calcolare e disegnare marcature su canvas o SVG" placement="top"}
```js
import {
  layoutAnnotations,
  paintAnnotations,
  annotationsSvg,
} from 'postext/annotate';

const shapes = layoutAnnotations(doc, [
  { id: 'r1', kind: 'highlight', range },
  { id: 'r2', kind: 'replace',
    range: r2, text: 'inviare' },
  { id: 'r3', kind: 'note',
    range: r3, label: '1' },
]);
paintAnnotations(ctx, shapes, {
  pageIndex: 0,
  scale: 2,
});
const svg = annotationsSvg(
  shapes, doc.pages[0], { pageIndex: 0 },
);
```
:::

## Scrivere direttamente sulla pagina

:index{term="integrazione!modifica in pagina"}Mostrare pagine e annotarle copre lettura e revisione, ma molti CMS editoriali vogliono fare un passo ulteriore: permettere all’autore di cliccare dentro una colonna impaginata e scrivere direttamente sul libro come in un elaboratore di testi, vedendo scorrere righe, colonne, note ed esercizi dal vivo senza mai abbandonare la vista finale.

Postext offre tre livelli di ingresso secondo il modo in cui l’applicazione conserva il documento:

1. **Editor pronto all’uso:** usa `createPageEditor()` o `<PageEditor>` se salvi Markdown. Una sola chiamata coordina visualizzatore modificabile, worker, cronologia e impaginazione anticipata.
2. **Ciclo proprio su Markdown:** attiva `editable: true` insieme ad `applyEdit()` se gestisci autonomamente worker o cronologia.
3. **Modello proprio:** con un albero di nodi o un documento collaborativo, il visualizzatore emette eventi `edit` sul Markdown da tradurre nelle tue operazioni interne.

### L’impaginazione di modifica (`editing: true`)

Comporre per la stampa e comporre mentre qualcuno digita impongono regole diverse per gli spazi invisibili. In stampa Postext ripulisce gli spazi residui a fine riga e scarta i paragrafi vuoti; durante la scrittura, invece, premere Spazio o Invio deve far avanzare il cursore e aprire un punto visibile dove continuare a digitare.

Attivare `editing: true` in `PostextContent` risolve questa tensione senza alterare la grafica: preserva spazi interni e iniziali, lascia sporgere gli spazi finali (`hangingSpaces`) senza sbilanciare le righe giustificate e offre fermate di cursore ai paragrafi e alle parti vuote degli esercizi. Quando esporti in PDF o EPUB, compila senza `editing: true` per ripulirli.

### L’editor di pagine e l’impaginazione anticipata

Il modulo `postext-viewer/editor` riunisce tutti questi tasselli in un’esperienza di scrittura fluida (:ref{id="dev-editing-loop"}). Dopo ogni pressione di tasto, `applyEdit()` aggiorna il Markdown effettuando l’escape della sintassi conflittuale (`syntax: 'text'`) e `createHistory()` raggruppa le raffiche in passi di annullamento.

Per disegnare ogni lettera entro il fotogramma successivo a 60 Hz senza attendere il Web Worker, l’editor abilita `ahead: true` (`createLayoutAhead`): ricalcola localmente il paragrafo attivo in **8,3 ms di mediana** (194 tasti su 200), mentre il worker ricompone l’intero capitolo in background e `setDocument()` scambia le pagine senza sfarfallii.

### Controllo dall’interfaccia e salvataggio sicuro

Collegare la barra strumenti è immediato: `apply()` esegue qualsiasi `inputType` (per esempio grassetto, corsivo o inserimento di un link), `undo()` e `redo()` governano la cronologia e `onEdit` con `preventDefault()` protegge aree bloccate o approvate. Per aggiornamenti esterni usa `setMarkdown()`, `setConfig()` e `settled()`, salva il testo sull’evento `change` e aggiorna il DOM ausiliario solo in `layout`. In React `<PageEditor>` si importa da `postext-viewer/editor/react` (senza trascinare il worker se usi solo il viewer), mentre con un modello proprio `editable: true` consegna ogni tasto, incolla e IME come evento `edit` pronto da sincronizzare con lo stato collaborativo o l’albero documenti.

:::callout{type="syntax" title="Montare l’editor completo in una chiamata" placement="top"}
```js
import { createPageEditor }
  from 'postext-viewer/editor';

const ed = await createPageEditor(el, {
  markdown,
  config,
  fonts: { resolve: fontFileUrl },
});
ed.on('change', ({ markdown }) => {
  store.save(markdown);
});
ed.on('layout', ({ document }) => {
  updatePageCounter(document);
});
```
:::

### Che cosa ricordare prima di attivare la modifica diretta

Prima di aprire la scrittura diretta sulla pagina nella tua applicazione, verifica quattro regole essenziali:

- **Separa modifica e stampa:** attiva `editing: true` solo mentre l’autore digita, per conservare spazi sporgenti e paragrafi vuoti; per esportare PDF, EPUB o bozze finali compila senza quel flag, in modo da ripulire ogni spazio residuo.
- **Non bloccare il fotogramma di digitazione:** salva il Markdown sull’evento sincrono `change` (con *debounce* verso il server), ma aggiorna contatori di pagina, sommari laterali o pannelli DOM esclusivamente nell’evento `layout`.
- **Riutilizza il worker tra i capitoli:** passa la tua istanza condivisa di `createLayoutWorker()` nell’opzione `worker` per non ricaricare i font cambiando capitolo e mantenere sempre calde le cache di misura tra le varie sezioni, ricordando di chiamare `destroy()` allo smontaggio della vista.
- **Proteggi le aree bloccate o approvate:** intercetta `onEdit` con `preventDefault()` per impedire modifiche su paragrafi già validati dalla redazione o su citazioni vincolate, restituendo un feedback chiaro all’autore prima che il testo cambi.
- **Misura su capitoli reali:** collauda raffiche di digitazione, Invio, Backspace e composizione IME sui tuoi capitoli più estesi per confermare che la latenza media resti comodamente sotto un fotogramma a 60 Hz anche su dispositivi di fascia media.

### Comporre il proprio flusso su misura

Se la tua applicazione adotta un documento collaborativo (CRDT o OT) o un albero di blocchi personalizzato, monta `postext-viewer` con `editable: true`, ricevi ogni tasto, incolla e sequenza IME come evento `edit` espresso in intervalli UTF-16 e traduci quell’intervallo nelle operazioni del tuo store condiviso: ogni collaboratore vedrà scorrere le pagine impaginate in sincronia.

Con geometria, ancore, marcature e modifica interattiva risolte nel browser, l’ultimo capitolo porta lo stesso motore sul server e ripercorre i requisiti di memoria, prestazioni e sicurezza in produzione.
