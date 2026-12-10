:::part{number="III" title="Oltre il testo corrente" palette="band=#1f7a6d"}
8. Pagine composte: modelli e cornici
9. Fumetti, partiture ed esercizi interattivi
:::

# Pagine composte: modelli e cornici {#composed lead="Non tutte le pagine sono un fiume continuo di colonne. Libri di testo, schede tecniche, infografiche e cataloghi si progettano con cornici precise in cui ogni pezzo ha il proprio posto. Postext custodisce la struttura in un modello e le parole nel Markdown." summary="Modelli di pagina, cornici con nome, cascata di sbordo, doppie pagine e mappe"}

Nei capitoli precedenti abbiamo lavorato con pagine a **flusso continuo**: scrivi paragrafi e lasci che il motore li distribuisca lungo colonne e pagine una dopo l’altra. Eppure una parte enorme dell’editoria funziona al contrario. Pensa a una doppia pagina di un libro scolastico, a una scheda riassuntiva, a un’infografica di rivista o a un catalogo prodotti: prima si disegna l’architettura visiva della pagina — una fascia per il titolo, una griglia di schede, una colonna laterale di dati, una mappa con etichette — e poi si riempie ogni spazio con il relativo contenuto.

Postext affronta questo mondo con le **pagine composte**:index{term="pagine composte"}, rispettando la stessa regola d’oro che governa l’intero motore: **nel modello non vive alcuna parola**; posizioni, dimensioni e riquadri vivono nella configurazione, mentre testo, figure ed etichette vivono sempre nel Markdown di ciascun capitolo del libro.

## Modelli di pagina, cornici e gruppi

:index{term="modelli di pagina"}Un **modello di pagina** si dichiara nella chiave `pageTemplates` della configurazione e funge da progetto architettonico di un tipo di pagina (mai di una singola pagina isolata). Come illustra la :ref{id="composed-template-flow"}, ogni modello riunisce tre ingredienti:

1. **Cornici (`frames`):** rettangoli identificati da un nome semantico (`title`, `lead`, `card`, `key`) con larghezza, altezza minima o fissa e uno stile attinto dai `calloutStyles` del libro. Così, se cambi bordo o tipografia della scheda negli stili di riquadro, tutte le pagine che usano quel modello si aggiornano insieme.
2. :index{term="cornici e griglie"}**Gruppi e griglie (`groups`):** consentono di impilare cornici in verticale, affiancarle in riga o distribuire una serie di schede in una **griglia (`grid`)** ripetibile (`repeat`). Se una scheda si allunga perché una traduzione è più estesa, le cornici sottostanti scorrono automaticamente con lei senza mai sovrapporsi.
3. **Decorazione (`decoration`):** fasce cromatiche, filetti, sfondi geometrici e connettori vettoriali disegnati dopo che le cornici hanno assunto la loro dimensione finale, così che una linea o una campitura possa agganciarsi al bordo inferiore di una cornice variabile e adattarsi da sola a ogni traduzione o ampliamento del testo.

:index{term="ereditarietà dei modelli (extends)"}Inoltre i modelli offrono **ereditarietà** (`extends`) e **varianti** per pagina pari e dispari: quando due tipi di pagina differiscono solo per una colonna o uno sfondo, il secondo eredita il primo e dichiara unicamente la variazione.

## Come si riempie un modello dal Markdown

Nel capitolo, una pagina composta si apre con quattro due punti (`::::page{template="sheet"}`) e si chiude con altri quattro (`::::`). Dentro il blocco, ogni contenitore `:::frame{slot="…"}` invia il proprio contenuto alla cornice corrispondente, mantenendo il testo pulito e modificabile senza coordinate manuali né stili mescolati:

:::callout{type="syntax" title="Anatomia di una pagina composta" placement="top"}
```markdown
::::page{template="sheet"}
## Postext in una pagina

Breve introduzione nella cornice di flusso.

:::frame{slot="card" label="Scrivere"}
Markdown arricchito e direttive.
:::

:::frame{slot="key" label="Scorciatoie"}
Premi :chip[Cmd+K] per cercare.
:::
::::
```
:::

Un dettaglio decisivo per l’accessibilità: l’ordine in cui screen reader, PDF/UA ed EPUB fluido percorrono la pagina è l’**ordine in cui i blocchi compaiono nel Markdown**, non l’ordine in cui i riquadri vengono disegnati a schermo. Così la lettura digitale preserva sempre il filo logico dell’autore.

## Che cosa succede quando il testo non ci sta

:index{term="cascata di sbordo"}Nell’editoria reale — e soprattutto traducendo in lingue più estese — un testo non entra quasi mai al primo colpo dentro una cornice chiusa. Invece di troncare parole alla cieca o invadere il riquadro vicino, Postext esegue la **cascata in quattro passi** mostrata nella :ref{id="overflow-cascade"} e si ferma al primo che risolve il problema:

1. **Cresce e spinge:** se la cornice ha altezza automatica, si allunga e sposta ordinatamente le cornici che dipendono da essa.
2. **Cede spazio flessibile:** le cornici marcate come comprimibili cedono margine o spaziatura interna per assorbire l’eccesso.
3. **Adattamento fine (`fit`):** se la cornice lo consente, il motore compone con discrezione testo o immagine in modo leggermente più compatto entro i limiti tipografici consentiti.
4. **Prosecuzione e avviso:** se nulla basta, il testo fluisce automaticamente verso una cornice collegata o una pagina di prosecuzione (con avviso automatico tipo *Continua a pagina…*) e registra l’evento nel pannello **Verifiche** insieme a un **registro di ricomposizione** che spiega ogni spostamento effettuato.

## Doppie pagine, connettori e mappe etichettate

Le pagine composte non si fermano a una singola facciata:

- :index{term="doppie pagine composte"}**Doppie pagine composte:** un modello può abbracciare due pagine affiancate come un’unica superficie continua per linee del tempo, mappe panoramiche o aperture di rivista, stabilendo quali elementi possono attraversare la piega e quali devono rispettare il margine centrale.
- :index{term="connettori dinamici"}**Connettori dinamici (`connectors`):** linee rette, gomiti ortogonali o alberi che collegano due cornici — o una cornice a un punto esatto di una fotografia — restando agganciati anche quando il testo fa crescere i riquadri.
- :index{term="mappe etichettate"}**Mappe e diagrammi con etichette vive (`:::figure` + `::label`):** l’illustrazione è salvata senza testo e ogni nome geografico o parte anatomica si scrive nel Markdown ancorata a coordinate normalizzate dell’immagine, con linee di richiamo e rilevamento automatico delle sovrapposizioni. Tradurre un’intera mappa significa semplicemente tradurre le sue righe `::label`, senza riaprire alcun editor vettoriale.

## Modificare i modelli visivamente nella Sandbox

Anche se puoi scrivere un modello a codice o generarlo via script, la Sandbox include una **modalità Grafica** interattiva: attivandola su una pagina composta appaiono la griglia, i margini e i contorni di ciascuna cornice. Puoi selezionare un riquadro, spostarlo o ridimensionarlo col mouse mentre le sue coordinate vengono salvate in millimetri, e scegliere se applicare la modifica a tutte le pagine che condividono quel modello o creare una variante derivata solo per la pagina corrente.

La pagina successiva ne è un esempio concreto: è composta con il modello `sheet` definito nella configurazione di questa stessa guida e riempita direttamente dalle ultime righe di questo capitolo.

## Test di stress (+30 %) e verifica automatica

Nei progetti con decine di pagine composte — come un sussidiario scientifico o un catalogo multilingue — conviene assicurarsi che nessuna cornice si sovrapponga o trabocchi quando il testo viene modificato o tradotto in una lingua più lunga.

L’ecosistema Postext automatizza questo controllo con verifiche specifiche integrate in `postext check` e nello script `composed_check.py`:

- :index{term="sbordi (frameOverflow)"}**`frameOverflow` e `frameCovered`:** segnalano all’istante se una cornice trabocca o se un riquadro resta parzialmente coperto da un altro (indicando in millimetri esatti di quanto convenga spostarlo).
- **`labelOverlap` e `labelOverflow`:** verificano in ogni lingua che le etichette di mappe e diagrammi non si calpestino a vicenda né escano dall’area dell’illustrazione.
- :index{term="test di stress (--stress)"}**Ordine di lettura e test di stress (`--stress 1.3`):** controllano che HTML e PDF taggato seguano esattamente l’ordine del Markdown e simulano un allungamento del 30 % di tutti i testi per scoprire punti fragili prima della traduzione.

:::callout{type="try"}
Passa alla pagina seguente (*Postext in una pagina*), attiva la modalità **Grafica** nell’anteprima della Sandbox e seleziona una qualsiasi delle sei schede. Osserva come puoi ispezionare la griglia a 3 colonne e modificare il testo di una scheda nel pannello **Testo** vedendo l’intera pagina adattarsi all’istante.
:::

## Quando scegliere flusso continuo o pagina composta

Puoi combinare entrambi i modelli nello stesso libro senza attriti: usa il **flusso continuo** per capitoli narrativi, saggi e spiegazioni estese in cui il testo può distribuirsi liberamente tra le pagine, e riserva le **pagine composte** (`::::page`) a tavole di apertura, schede tecniche, infografiche, mappe etichettate o pagine di ripasso la cui architettura spaziale è parte integrante del messaggio.

Una buona regola pratica è chiedersi se il lettore perderebbe comprensione qualora due riquadri finissero separati su fogli diversi. Se la risposta è sì, un modello con cornici e griglie protegge quella relazione visiva rispetto a future modifiche e traduzioni più lunghe, mantenendo intatti tipografia, palette viva e ordine di lettura accessibile del resto dell’opera.

Nella pagina dispari a fronte vedrai il risultato reale: il modello `sheet` dichiarato nella configurazione di questa guida compone le sei schede e la fascia inferiore direttamente dal Markdown che chiude questo capitolo.

::::page{template="sheet"}

## Postext in una pagina

Un libro in Postext nasce da due elementi distinti: contenuto pulito in Markdown arricchito e progetto grafico dichiarativo nella configurazione. Cambia uno qualsiasi dei due e tutte le pagine, i rimandi e gli indici si ricompongono in una frazione di secondo.

:::frame{slot="card" label="1 · Scrivere"}
Redigi in **Markdown arricchito** nel tuo editor o nel pannello *Testo* della Sandbox.

Usa titoli semantici (`#`, `##`), rimandi `:ref` per figure e tabelle, riquadri `:::callout`, note `[^1]`, formule `$…$`, codice, fumetti `:::strip`, partiture `abc` ed esercizi `:::exercise`.

Il testo non dichiara mai millimetri: esprime solo significato.
:::

:::frame{slot="card" label="2 · Progettare"}
Descrivi l’estetica del libro nella **configurazione** o nei pannelli di *Grafica*.

Controlla formato, margini speculari, griglia della linea di base, colonne, font, tinte piatte, capilettera, pagine di parte, riquadri e modelli di pagine composte.

Salva ogni stile come progetto grafico riutilizzabile per l’intera collana.
:::

:::frame{slot="card" label="3 · Comporre"}
Il motore analizza il testo, misura su **canvas senza toccare il DOM** (300–600× più veloce) e divide interi paragrafi in WebAssembly con **Knuth–Plass**.

Sette passaggi in ciclo bilanciano colonne, evitano orfane, vedove e righe corte, collocano flottanti dopo la citazione e creano l’**Albero Virtuale del Documento (VDT)**.
:::

:::frame{slot="card" label="4 · Verificare"}
Il pannello **Verifiche** e `postext check` controllano l’intero libro mentre scrivi.

Segnalano rimandi rotti, contrasto insufficiente (WCAG AA/AAA), foto sotto i 300 dpi, glifi mancanti, sbordi nelle cornici e testo finito nella configurazione.

Un clic su ogni avviso porta alla riga esatta del Markdown.
:::

:::frame{slot="card" label="5 · Pubblicare"}
Da un unico calcolo nascono **cinque output** sempre sincronizzati:

- **Canvas e Folio 3D:** vista dal vivo e libro fisico su carta reale.
- **HTML:** lettura web con video ed esercizi interattivi.
- **PDF e PDF/X:** documento PDF/UA o fogli CMYK da stampa.
- **EPUB 3 e SCORM:** libro fisso o fluido e corsi per Moodle.
:::

:::frame{slot="card" label="6 · Automatizzare"}
L’intero progetto viaggia in un solo file aperto **`.postext`** con capitoli, configurazione, risorse e font.

Compila con `postext build --watch`, scambia file con **Word (`.docx`)** e **InDesign (`.idml`)**, incorpora il viewer React o migra libri con agenti IA tramite **WebMCP** e `postext-port`.
:::

:::frame{slot="key" label="Scorciatoie e traccia di lettura"}
Questa scheda completa è una **vera pagina composta** (`::::page{template="sheet"}`): fascia superiore, griglia 3×2 e questa banda vivono nel modello `sheet`, mentre le parole stanno nel Markdown del capitolo 8. Nella Sandbox premi :chip[Cmd+F] / :chip[Ctrl+F] per cercare, :chip[Cmd+Z] per annullare e :chip[Esc] per chiudere le finestre.
:::

::::
