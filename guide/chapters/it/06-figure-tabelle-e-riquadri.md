# Figure, tabelle, riquadri e note {#boxes lead="Un libro vivo non è soltanto un fiume di paragrafi. Attorno al testo principale convivono diagrammi vettoriali, tabelle che attraversano più pagine, riquadri con identità propria, segni in linea, note a piè di pagina e un indice analitico che ricorda ogni termine." summary="Flottanti, aree sicure, tabelle, vettori SVG, riquadri, chip, note e indice"}

Tutto ciò che affianca il testo corrente senza essere un semplice paragrafo — illustrazioni, fotografie, grafici SVG, tabelle di dati e video — prende in Postext il nome di **risorsa**. Separare le risorse dal testo in Markdown offre un vantaggio immediato: definisci una sola volta immagine, testo alternativo, didascalia e regole di posizionamento, lasciando al motore il compito di numerarle e collocarle nel miglior spazio disponibile.

## Come flottano le figure (senza mai perdere il filo)

:index{term="flottanti"}Quando citi un’illustrazione tramite `:ref{id="…"}` — come facciamo qui con la :ref{id="float-placement-safezone"} —, il motore stampa automaticamente l’etichetta numerata (*Figura 6.1*) e cerca il primo spazio valido **dopo** quel rimando, seguendo l’ordine rigoroso illustrato dalla figura stessa: prima il piede della stessa colonna, poi la testa e il piede della colonna successiva e, per elementi ampi (`span: "page"`), la testa o il piede della pagina seguente.

Quattro principi garantiscono che un elemento flottante non disorienti mai il lettore:

- **Non compare mai prima del rimando** né viene rimpicciolito in modo sproporzionato pur di incastrarlo in uno spazio minuscolo.
- **Mantiene l’ordine dentro ciascuna sequenza:** la Figura 6.2 non uscirà mai prima della Figura 6.1, ma una tabella in attesa di spazio non blocca il cammino delle figure.
- **Non sfugge dal proprio capitolo:** le aperture di capitolo e le pagine di parte agiscono come barriere invalicabili.
- **Si allinea alla griglia della linea di base:** tanto le fasce superiori quanto le didascalie delle figure al piede poggiano in registro con il testo vicino.

:index{term="scontorno del testo"}:index{term="area sicura (safeArea)"}:index{term="tavole (plate)"}I campi di posizionamento disponibili sono riassunti nella :ref{id="placement-options"}. Oltre a flottare, una fotografia può essere dichiarata come **tavola** (`plate: true` oppure `plate: "bleed"` per riempire la pagina al vivo senza testatine né numeri), può far scorrere il testo attorno al riquadro o lungo la sagoma scontornata (`wrap: "contour"`), e può definire un’**area sicura** (`safeArea`): un rettangolo protetto che permette al motore di ritagliare qualche millimetro di cielo o bordo per bilanciare una colonna senza mai intaccare il soggetto principale.

## Vettori nitidi, tabelle divise e video con QR

:index{term="figure vettoriali SVG"}I diagrammi **SVG** vengono disegnati come vettori nativi in Canvas, HTML e PDF: curve di Bézier, tratti sottilissimi, trasparenze e maschere di ritaglio mantengono nitidezza infinita ingrandendo il PDF, come dimostrano la :ref{id="vector-rosette"}, la :ref{id="vector-chart"} e la :ref{id="vector-clip"}. Ancora meglio: il testo dentro un SVG resta testo vero con font incorporati, selezionabile e ricercabile nel PDF, e traducibile in ciascuna lingua del libro senza riaprire un software di grafica. Per la stampa a un solo colore, un’opzione ricolora tutti i diagrammi nei toni di un unico inchiostro in base alla luminanza.

:index{term="tabelle!intestazione ripetuta"}:index{term="tabelle divise"}Le **tabelle** funzionano come risorse strutturate con intestazioni ripetibili, celle unite, allineamenti e stili globali. Se una tabella supera l’altezza della pagina, Postext la divide automaticamente tra più pagine ripetendo le righe di intestazione, aggiungendo *(cont.)* alla didascalia, chiudendo ogni spezzone con un avviso *Continua* ed evitando sempre di tagliare a metà celle unite.

:index{term="video con QR"}I **video** si comportano come una risorsa qualsiasi con numerazione propria (*Video 1.1*). Nella vista HTML, in EPUB e sulla pagina 3D di Folio si riproducono direttamente; in stampa PDF Postext compone il fotogramma di copertina con un’icona di riproduzione e un codice QR che apre il video dalla carta.

## Riquadri, annidamento e segni in linea

Per mettere in risalto definizioni, avvisi, esercizi o incisi visivi, Postext offre `:::callout{type="…"}`:index{term="riquadri"}. La configurazione definisce stili riutilizzabili — questa guida usa *Provalo*, *Idea chiave*, *Nel Markdown*, *Nota tecnica*, *Citazione in evidenza*, *Inciso* e *In cifre* — controllando sfondo, filetti, bande, angoli, tipografia e comportamento nel flusso o flottante al piede di colonna.

:index{term="riquadri!annidati"}Un riquadro può persino **annidarsi dentro un altro** per combinare contesti — per esempio un’istruzione pratica dentro una nota tecnica — oppure ospitare colonne bilanciate al suo interno con `:::columns`:

:::callout{type="note" title="Due riquadri in un unico blocco"}
Questo riquadro esterno è una *Nota tecnica* con `keepTogether: true`, perciò viaggia insieme al riquadro interno come un’unità indivisibile.

:::callout{type="try"}
Nel pannello **Testo**, individua questo blocco e cancella la riga `:::` che chiude il riquadro interno. Il pannello **Verifiche** ti segnalerà subito il blocco rimasto aperto.
:::

Dopo il riquadro interno, quello esterno riprende il proprio stile originale senza perdere coerenza.
:::

Se un commento non deve interrompere la lettura principale, aggiungi l’attributo `placement="bottom"` (o `"top"`) perché flotti come una figura verso il bordo della colonna, esattamente come il riquadro con filetto dorato che vedi al piede.

:index{term="riquadri!flottanti"}:::callout{type="aside" placement="bottom" title="Riquadro flottante con segnaposto"}
Questo stile *Inciso* sostituisce lo sfondo pieno con una colonna sottile formata da un punto e un filetto dorato verticale (`marker`), e flotta al piede della colonna senza spezzare la frase che lo precede.
:::

:index{term="chip e campioni (:chip)"}All’interno della stessa riga di testo disponi anche di microcomponenti editoriali: `:chip[Esc]` disegna un tasto :chip[Esc], `:chip[attivo]{style="state"}` mostra uno stato :chip[attivo]{style="state"}, `:mark[parola chiave]` applica una :mark[sottile evidenziazione] e `:swatch{color="#1f7a6d"}` inserisce un campione di colore :swatch{color="#1f7a6d"} nel mezzo della frase.

## Note a piè di pagina e indice analitico automatico

Le **note a piè di pagina**:index{term="note a piè di pagina"} si scrivono con `[^id]` subito dopo la parola annotata[^nota-esempio] e si definiscono in qualsiasi punto del capitolo con `[^id]: testo`. Postext le numera automaticamente in ordine di lettura — per capitolo, sull’intero libro o ripartendo a ogni pagina —, le colloca sotto un filetto breve al piede della stessa colonna in cui compare il richiamo e garantisce che richiamo e nota non finiscano mai su pagine diverse.[^nota-equilibrio] Se preferisci raccoglierle alla fine del capitolo, basta impostare `footnotes.placement` su `'chapterEnd'`.

[^nota-esempio]: Questa è una vera nota a piè di colonna, definita più sotto nel Markdown e numerata automaticamente dal motore.

[^nota-equilibrio]: Nel bilanciare le colonne, Postext sottrae l’altezza esatta delle note al piede affinché la pagina continui a chiudersi alla pari.

L’**indice analitico**:index{term="indice analitico"} si alimenta invece con segni inseriti nel punto in cui spieghi ogni concetto: `:index[termine]` stampa la parola e la registra, mentre `:index{term="PDF!accessibile"}` crea una sottovoce silenziosa senza alterare la frase. Alla fine del libro, la direttiva `:::index` ordina tutte le voci secondo l’alfabeto della lingua, raggruppa gli intervalli di pagine consecutive e trasforma ogni numero in un link cliccabile nel PDF.

## Tabelle avanzate e tipi di risorsa personalizzati

Le tabelle di Postext supportano molto più di semplici righe di testo. Ogni cella può contenere Markdown in linea, più paragrafi, brevi elenchi, uno sfondo proprio — utile per evidenziare totali o codici colore — e persino una piccola immagine o icona. Lo stile globale `tableStyle` regola tipografia, riempimento dell’intestazione, spaziatura interna e tracciato dei filetti (`grid`, `horizontal`, `outer` o `none`), e l’editor della Sandbox consente di trasporre righe e colonne con un solo clic.

Oltre alle sequenze predefinite (*Figura*, *Tabella* e *Video*), puoi dichiarare tutti i **tipi di risorsa personalizzati**:index{term="risorse!tipi personalizzati"} che servono alla tua opera — *Mappa*, *Tavola*, *Grafico*, *Documento* o *Esempio*. Ogni tipo definisce nome singolare e plurale, prefisso abbreviato per i rimandi (`Map.`), modello di numerazione (`{h1}.{n}` o progressivo sull’intero libro), stile di didascalia e posizionamento predefinito.

## Riquadri con grafica dedicata e riferimenti incrociati

:index{term="riquadri!con grafica dedicata"}Quando un riquadro deve disporre elementi con precisione grafica — per esempio una scheda biografica, una card con due valori affiancati o un’etichetta sopra un tracciato — lo stile di riquadro può definire un proprio **layout grafico (`design` + `setsContent: true`)**. In quel layout i segnaposto `{boxText}`, `{boxText.1}` e `{boxText.2}` leggono ciascun paragrafo del blocco `:::callout` e lo disegnano nella sua posizione esatta senza spostare una sola parola dal Markdown alla configurazione.

Per orientare il lettore nelle opere estese, combina le voci dell’indice con attributi avanzati: `main` mette in grassetto la pagina in cui il concetto è definito, `range="start"` e `range="end"` segnalano una trattazione estesa su più pagine (per esempio *28–31*), e `see` o `seealso` generano automaticamente rimandi (*vedi anche…*). L’indice analitico cresce così in modo organico insieme al manoscritto.

:::callout{type="concept" title="Una sola fonte per note, didascalie e indice"}
Nulla si desincronizza riscrivendo un capitolo: se sposti una sezione dal capitolo 6 al capitolo 3, Postext rinumera le figure, trasferisce le note a piè di pagina e ricalcola ogni voce dell’indice analitico nella stessa passata.
:::

## Didascalie, crediti, testo alternativo e master PDF

La didascalia di una figura o tabella è molto più di una riga isolata sotto il riquadro. In Postext `captionStyle` stabilisce la distanza esatta dalla risorsa, lo stile del prefisso (*Figura 6.1* in grassetto nel colore di parte) e il formato della riga di **nota o credito** (`note`), pensata per indicare la fonte dei dati, l’autore di una fotografia o la licenza Creative Commons in un corpo minore e tono neutro.

:index{term="master PDF (pdfFile)"}Se disponi già di un diagramma complesso in Adobe Illustrator o di una tavola tecnica in PDF vettoriale con inchiostri CMYK o font speciali, puoi allegarlo alla risorsa come **master di stampa (`pdfFile`)**: nell’anteprima web compare la versione leggera in SVG o PNG, ma nella generazione del PDF finale Postext incorpora direttamente il master vettoriale originale senza alcuna perdita.

## Buone pratiche per immagini e riquadri in produzione

Per mantenere i capitoli illustrati leggeri, accessibili ed equilibrati:

- **Scegli la larghezza con intenzione:** riserva `span: "page"` ai diagrammi panoramici e alle tabelle con molte colonne, e usa `span: "column"` per grafici compatti o confronti brevi.
- **Dichiara `width` e `height` nelle immagini bitmap:** conoscere la proporzione esatta dal manifest consente di riservare lo spazio senza salti prima ancora di decodificare l’immagine.
- **Non appesantire i riquadri:** un buon riquadro mette a fuoco un’idea in quattro-otto righe; se supera mezza colonna, valuta di impostare `keepTogether: false` per consentire una divisione pulita tra colonne lasciando almeno due righe per lato.

:::callout{type="try"}
Fai clic sulla didascalia di uno qualsiasi dei tre diagrammi vettoriali di questo capitolo nel Canvas della Sandbox, cambia il suo posizionamento nel pannello **Risorse** da `auto` a `top` e osserva la pagina ribilanciarsi all’istante.
:::

Con figure, tabelle, riquadri, note e indice coordinati da un’unica sorgente, il passo successivo consiste nello scalare queste regole a libri interi articolati in parti e pubblicati in più lingue e sistemi di scrittura.
