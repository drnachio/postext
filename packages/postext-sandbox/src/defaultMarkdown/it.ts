export const DEFAULT_MARKDOWN_IT = `---
title: "Postext"
subtitle: "Un compositore programmabile per il web"
author: "Ignacio Ferro"
publishDate: "2026-10-04"
---

# Postext {style="cover" toc="false" kicker="Motore di impaginazione open source · La guida" publisher="postext.dev · Licenza MIT · Ogni pagina di questo libro è stata composta da Postext nel tuo browser"}

# Indice {style="contents" toc="false"}

:::toc

:::callout{type="colophon"}
**La guida di Postext** è il libro di esempio che accompagna la Sandbox. È insieme una visita al motore e una sua dimostrazione: la copertina, l’indice che si numera da sé, le pagine di parte, le aperture di capitolo, le testatine, ogni figura e ogni tabella flottante sono impaginate da Postext, nel tuo browser, a partire dal Markdown che puoi aprire nell’editor.

Composto in Fraunces, Lora, Bricolage Grotesque, Geist e Geist Mono, forniti da Google Fonts. I diagrammi sono semplici file SVG, disegnati come vettori nel canvas, nella vista HTML e nel PDF. Cambia qualsiasi cosa (una parola, un margine, un colore della palette) e il libro si ricompone.

Postext è open source, con licenza MIT. Testo © 2026 Ignacio Ferro e i contributori di Postext.
:::

:::part{number="I" title="Fondamenti" palette="band=#2b4acb"}
1. Perché Postext
2. Come funziona il motore
:::

# Perché Postext {lead="La tipografia a stampa ha impiegato cinque secoli a imparare come si compone una pagina; i browser hanno imparato a disporre un’interfaccia. Postext porta la prima nei secondi: un motore di impaginazione che trasforma il Markdown in pagine composte secondo le regole dell’editoria." summary="La distanza tra il web e la pagina, e che cosa la colma"}

Postext è un **motore di impaginazione open source** che porta sul web il mestiere della tipografia professionale a stampa. Riceve **contenuto semantico**, scritto in Markdown arricchito, e un oggetto di configurazione:index{term="configurazione"}, e calcola un’impaginazione completamente risolta in cui ogni riga, ogni titolo, ogni figura e ogni tabella ha una posizione precisa, misurata in vere unità tipografiche. Quell’impaginazione viene poi disegnata da tre renderer (un’anteprima dal vivo su canvas, HTML posizionato e un PDF pronto per la stampa) che leggono tutti la stessa geometria, così ciò che vedi sullo schermo è esattamente ciò che va in stampa; dalle stesse pagine si scrive anche un e-book EPUB 3.

Questo libro è la dimostrazione di sé stesso. La copertina, l’indice che si numera da solo, le pagine di parte in quattro colori, la fascia che apre ogni capitolo, le testatine in cima a queste pagine e ogni figura che va da sola al suo posto sono stati impaginati da Postext, nel tuo browser, un momento fa. Niente qui è stato collocato a mano: il Markdown dice soltanto che cosa sono le cose, e la configurazione decide che aspetto hanno.

:::callout{type="try"}
Apri il pannello **Testo** e scegli questo capitolo nel selettore dei capitoli, in cima al pannello. Cambia una parola di questo paragrafo, o cancella una frase: la pagina si ricompone, le colonne si ribilanciano e i numeri di pagina dei capitoli successivi si adeguano.
:::

Se preferisci prima guardare, il :ref{id="postext-showreel"} racconta tutto in due minuti; nella vista Folio si riproduce sulla pagina stessa.

## Come leggere questo libro

Il libro è diviso in quattro parti. **Fondamenti**, la parte in cui ti trovi, spiega il problema che Postext risolve e come è costruito il motore: che cosa entra, che cosa esce e che cosa succede nel mezzo. **Il mestiere** riguarda la tipografia: come si compone una riga, come si inquadra una pagina, dove vanno figure, tabelle e riquadri, come una serie di capitoli diventa un libro e come un libro vive in più lingue. **Oltre il testo corrente** compone pagine che non sono un flusso di colonne: pagine composte, fumetti, musica ed esercizi. **In pratica** passa agli strumenti: il formato del documento, la Sandbox, gli output e la stampa, la riga di comando e gli agenti, e il progetto che li circonda.

Ogni capitolo si apre con una breve introduzione sulla sua fascia, e quasi tutti chiudono le loro sezioni con un riquadro intitolato _Provalo nella Sandbox_: un piccolo esperimento che puoi fare su questo stesso libro, subito, per vedere la funzione all’opera. Niente di ciò che fai può rompere qualcosa (**Ripristina l’originale…**, nel menu della riga della guida nel pannello **Libri**, lo riporta com’era all’origine), quindi cambia pure liberamente. I capitoli si possono leggere in qualsiasi ordine; quando uno dipende da un altro, lo dice.

## Layout applicativo e impaginazione editoriale

Il CSS moderno è uno strumento notevole per costruire interfacce utente. Flexbox, Grid, le container query e l’anchor positioning danno agli sviluppatori un controllo fine sulla disposizione dei componenti in una viewport. Ma il CSS è nato per il _layout applicativo_, mentre la lettura di testi lunghi ha bisogno di _impaginazione editoriale_. Sono due problemi diversi:

- **Il layout applicativo** dispone componenti interattivi (pulsanti, moduli, schede, menu di navigazione) dentro una viewport che il lettore scorre liberamente
- **L’impaginazione editoriale** fa scorrere testo, figure, tabelle e riquadri attraverso una sequenza di pagine e colonne fisse, seguendo regole affinate in secoli di stampa

Il confronto della :ref{id="feature-comparison"} riassume dove i due approcci divergono quando il documento è lungo. (Basta citarla: la tabella va da sola nel primo spazio libero dopo questo paragrafo, e non la collochi mai due volte.)

La differenza è di natura, non di grado. Un’interfaccia si adatta alla finestra che la contiene, e il lettore la percorre a piacere; una pagina, invece, ha una dimensione fissa, un inizio e una fine, e tutto ciò che contiene deve essere risolto entro quei limiti: che cosa entra in questa colonna e che cosa passa alla successiva, dove va ogni figura, come finisce ogni riga e ogni paragrafo. Sono queste decisioni a fare la qualità di un libro, e nessuna si può prendere guardando un singolo elemento isolato, per quanta cura si metta nello stile di ciascuno.

Il CSS risolve il primo caso in modo brillante. Per il secondo, la piattaforma non ha mai offerto le primitive che contano:

1. **Colonne bilanciate che conoscono il proprio contenuto.** La proprietà CSS _columns_ fa scorrere il testo, ma non sa pareggiare le colonne regolando lo spazio sopra i titoli o la spaziatura di un paragrafo; non ha la nozione di una figura o di una tabella che deve flottare in testa alla prossima colonna libera, e non sa tenere un titolo insieme al paragrafo che introduce quando cade un cambio di colonna.
2. **Difetti di fine paragrafo e di fine colonna.** _Orfane_ e _vedove_ esistono in CSS, ma i browser le supportano in modo disomogeneo e non vedono la geometria dell’intera pagina; e non c’è alcuna regola per la _riga finale troppo corta_, la parola breve rimasta sola sull’ultima riga di un paragrafo.
3. **Divisione in righe dell’intero paragrafo.** I browser vanno a capo in modo greedy, una riga alla volta, e possono solo distribuire lo spazio avanzato dentro ciascuna riga, mentre una giustificazione equilibrata richiede di valutare tutto il paragrafo in una volta.
4. **Un ritmo verticale condiviso.** Libri e riviste posano ogni riga su una griglia della linea di base comune a tutte le colonne della pagina, e il CSS non ha una primitiva che agganci le righe a una griglia attraverso colonne e pagine.
5. **L’apparato di un libro.** Testatine che conoscono il capitolo, numeri di pagina in sequenze romane o arabe, capitoli che iniziano su una pagina pari o dispari e un indice con i veri numeri di pagina: niente di tutto questo esiste in un documento che scorre, che di pagine non ne ha.

:::callout{type="quote" placement="top"}
_La tipografia editoriale è un problema di soddisfacimento di vincoli. Al browser non è mai stato dato il linguaggio per enunciarli._
:::

Il CSS descrive con grande dettaglio l’_aspetto_ di una singola porzione di testo. Ciò che gli manca è l’_ottimizzazione globale_: la capacità di valutare un intero paragrafo, un’intera colonna e un’intera pagina prima di fissarne una. Un browser sistema ogni riquadro appena lo incontra, e non torna mai indietro a spostare una riga una volta impaginato il riquadro successivo; un compositore torna indietro di continuo, perché una decisione presa al piede di una pagina può annullarne una presa in testa. Postext lavora come il compositore: impagina l’intero capitolo, poi lo rivede e ripete le sue passate finché nulla si muove più.

## Che cosa manca agli strumenti esistenti

Altri strumenti affrontano parti del problema. I programmi di videoscrittura impaginano. Adobe InDesign offre un controllo editoriale completo. LaTeX resta il riferimento per la composizione accademica e matematica. Ma nessuno di loro è stato pensato per il web, e i loro presupposti li rendono difficili da inserire in un flusso di sviluppo moderno:

- Non si possono incorporare come componente di un’applicazione web
- Il loro output è statico, e raramente conserva la struttura semantica su cui si basano gli strumenti di accessibilità
- I loro formati sorgente sono proprietari, binari o difficili da generare da codice
- Vivono fuori dalla catena di strumenti frontend che un team web usa già

Postext prende una posizione diversa, riassunta nella :ref{id="tools-comparison"}. È una **libreria JavaScript** che gira nel browser, legge il Markdown, applica le regole della tipografia professionale e restituisce un’impaginazione che puoi disegnare come canvas, HTML o PDF, oppure scrivere come e-book EPUB. È fatta per essere incorporata, configurata ed estesa dagli sviluppatori che vogliono pagine di qualità editoriale senza lasciare i propri strumenti, e configurata dai grafici, che non hanno mai bisogno di toccare il codice. Chi scrive, invece, resta nel Markdown.

## Un mestiere dalla lunga memoria

Le regole che Postext segue non sono state inventate per lui. Una riga comoda contiene tra 45 e 75 caratteri, ed è per questo che i testi lunghi si compongono in colonne e non in righe larghe quanto la pagina. Il testo è giustificato o in bandiera, ma in entrambi i casi la sua tessitura deve essere uniforme, senza i vuoti che si aprono in canali di bianco quando troppe righe lasche si accumulano una sull’altra. Ogni riga della pagina poggia su una griglia della linea di base comune, così le righe si fronteggiano attraverso l’intercolonna e, in trasparenza, coincidono con quelle del retro del foglio. I titoli restano con il testo che annunciano, un paragrafo non lascia sola la sua prima o la sua ultima riga sul bordo di una colonna, e una figura compare dopo la frase che la cita, mai prima.

Per secoli queste regole sono state applicate a mano, da compositori che leggevano ogni pagina prima che andasse in stampa. Dal 1978 TeX ne ha applicate molte automaticamente, ma a pagine stampate, lontano dal browser. L’editoria da scrivania ne ha trasformate altre in software, ma quel software è rimasto un mondo a parte, con i suoi file e i suoi strumenti. Ciò che non è mai esistito è un motore che le applicasse automaticamente, a partire da testo strutturato, nell’ambiente in cui oggi si legge di più. È di questo vuoto che parla questo libro.

## A chi serve Postext

Postext è utile ovunque un testo lungo e strutturato debba sembrare progettato e non semplicemente mostrato:

- **Editori e redazioni** che vogliono ottenere dalla stessa sorgente un PDF pronto per la stampa, un’edizione fedele a schermo e un e-book, senza tenere allineate impaginazioni separate
- **Piattaforme di documentazione e di formazione** i cui libri di testo, manuali e corsi hanno bisogno di figure, tabelle, rimandi numerati e matematica composti a dovere su ogni pagina
- **Sviluppatori** che costruiscono esperienze di lettura (rapporti, riviste, cataloghi, documenti generati) e vogliono la qualità editoriale da una libreria anziché da un’applicazione desktop
- **Grafici e tipografi** che vogliono descrivere un progetto una sola volta, come insieme di regole, e vederlo applicato con coerenza su centinaia di pagine, e modificarlo in un punto solo

## Che cosa Postext non è

Postext non sostituisce il CSS per le interfacce; è un motore specializzato per contenuti lunghi e strutturati. Non è un editor WYSIWYG: scrivi Markdown e descrivi il progetto grafico, e il motore compone le pagine. Non carica i font al posto tuo: il motore misura con i font già caricati, quindi una pagina deve caricare i suoi caratteri prima di impaginare. E il motore di impaginazione misura ogni riga su un canvas: nel browser usa quello del browser, in Node, Bun o Deno gliene dà uno una libreria, ed è così che la riga di comando compone libri interi senza browser.

# Come funziona il motore {#engine lead="Entrano il Markdown e un oggetto di configurazione; esce un albero in cui ogni riga ha una posizione in unità reali. In mezzo c’è una breve pipeline che misura il testo senza toccare il DOM e itera finché la pagina non si assesta." summary="Analisi, misura, impaginazione, convergenza"}

Il modo più rapido per capire che cosa sa fare Postext è seguire un documento mentre lo attraversa. Il motore è una pipeline, schematizzata nella :ref{id="layout-pipeline"}, in cui ogni fase affina un’unica rappresentazione del documento condivisa in memoria. La pipeline è anche pura: a parità di contenuto e di configurazione produce sempre la stessa impaginazione, le stesse pagine riga per riga.

## Contenuto e configurazione

Nella pipeline entrano due cose, un testo e un progetto grafico, ed entrambe sono fatte per essere lette e modificate da persone, con un editor di testo qualunque:

1. **Contenuto** in Markdown arricchito
   - Titoli, paragrafi, elenchi, enfasi, citazioni in blocco e matematica
   - Direttive per interruzioni di pagina, numerazione delle pagine, parti, riquadri e indice
   - Rimandi a risorse (figure, diagrammi SVG e tabelle) dichiarate per id fuori dal testo
   - Un front matter YAML facoltativo con titolo, sottotitolo, autore e data
2. **Configurazione** che descrive il progetto grafico
   - Formato della pagina, margini, abbondanza e numerazione delle pagine
   - Struttura delle colonne, intercolonna e filetti tra le colonne
   - Testo corrente, titoli, elenchi, didascalie, tabelle e matematica
   - Stili dei titoli, stili di paragrafo, stili dei riquadri, parti e pagina dell’indice
   - Testatine, una palette di colori con nome e le opzioni di output del PDF

Tenerli separati è una scelta deliberata. Lo stesso Markdown può diventare un tascabile, una rivista a due colonne o un libro di testo con una colonna laterale, cambiando soltanto la configurazione.

## Analisi

Il parser legge il Markdown arricchito e produce un elenco piatto di blocchi: titoli, paragrafi, citazioni in blocco, voci di elenco, formule in display e le direttive che danno forma al libro. Non decide nulla sull’impaginazione: unisce le righe di un paragrafo, tiene traccia dell’annidamento degli elenchi, separa il testo di un titolo dai suoi attributi, risolve ogni \`:ref\` rispetto alle risorse dichiarate fuori dal testo e registra, per ogni blocco, l’intervallo esatto della sorgente da cui proviene.

Nello stesso momento si analizza la formattazione in linea. Grassetto, corsivo e la loro combinazione, apici e pedici, matematica in linea, campioni di colore e rimandi diventano porzioni tipizzate all’interno del paragrafo, così la fase di misura può dare a ciascuna il proprio font e il proprio colore.

## Misurare senza il DOM

Prima di collocare qualunque cosa, il motore deve sapere quanto spazio occupa ogni elemento, ed è qui che comincia l’intero progetto. Misurare il testo in un browser di solito significa disegnarlo nella pagina e rileggerne le dimensioni, un reflow che su un documento lungo può bloccare il thread principale per centinaia di millisecondi.

Postext misura attraverso _pretext_:index{term="pretext"}, una libreria di misura del testo senza DOM che usa le metriche dei font del canvas e pura aritmetica. Il suo passo costoso, preparare un testo per un dato font, viene messo in cache; impaginarlo a una data larghezza non costa quasi nulla. Questo approccio è da 300 a 600 volte più veloce della misura tramite reflow, come rende evidente la :ref{id="measurement-speed"}, e sopra di esso il modulo di misura del motore aggiunge le sequenze miste di grassetto, corsivo e matematica, la sillabazione, la giustificazione e la divisione ottimale in righe. Ogni risultato viene messo in cache sotto una chiave che comprende il testo, i font, la larghezza e ogni opzione che può cambiare una riga, così scrivere in un paragrafo fa rimisurare quel paragrafo e nient’altro.

Il caricamento dei font è l’unica parte della misura che il motore lascia a chi lo ospita. Misurare con un font non ancora arrivato significherebbe misurare il font di ripiego, e ogni riga si sposterebbe all’arrivo del carattere vero. La libreria si aspetta quindi che i font siano caricati prima della prima costruzione, e offre un modo per svuotare le sue cache di misura quando un font arriva in ritardo, così la costruzione successiva misura di nuovo con le metriche giuste. La Sandbox lo fa automaticamente: carica ogni famiglia nominata dalla configurazione, da [Google Fonts](https://fonts.google.com) o dal pannello Font, prima di impaginare una pagina.

## Un divisore di righe in WebAssembly

La parte del motore che fa più aritmetica è il divisore di righe, che valuta ogni modo di dividere un paragrafo. È scritto in Rust e compilato in WebAssembly:index{term="WebAssembly"}, un modulo di circa trenta kilobyte dentro il pacchetto, e sceglie esattamente gli stessi a capo della versione TypeScript, così un libro si compone allo stesso modo con l’una o con l’altra. In questo modo il divisore è da due a tre volte più veloce, e un libro intero si impagina circa il quindici per cento più in fretta. Sul thread principale di una pagina il modulo si compila in background, e finché non è pronto, o dove WebAssembly manca o è bloccato, risponde il divisore TypeScript. In ogni caso sulla pagina non cambia nulla.

## Sette passaggi e un ciclo

L’impaginazione vera e propria si svolge in sette passaggi:

1. **Strutturazione del contenuto**: analizza il Markdown in un elenco piatto di blocchi e risolve le risorse per id
2. **Misura del testo**: compone ogni paragrafo in righe alla larghezza che occuperà
3. **Collocazione in pagine e colonne**: riempie pagine e colonne, riservando lo spazio per le testatine e per i riquadri a tutta larghezza
4. **Collocazione delle risorse**: fa flottare ogni figura e tabella citata nel primo spazio libero dopo il suo rimando
5. **Rifinitura tipografica**: applica le regole che tengono i titoli con il loro testo e gli elenchi con la frase che li introduce
6. **Bilanciamento delle colonne**: pareggia le colonne di ogni pagina
7. **Ritmo verticale**: riporta il testo sulla griglia della linea di base dopo ogni elemento che la interrompe, come una figura, una formula in display o un riquadro

Questi passaggi dipendono l’uno dall’altro in modo circolare. Tenere un titolo con il suo paragrafo può spingerli entrambi nella colonna successiva; quello spostamento può lasciare una vedova; correggere la vedova riporta indietro una riga, il che può separare di nuovo il titolo. Postext risolve il circolo con il **ciclo di convergenza**:index{term="ciclo di convergenza"} della :ref{id="convergence-loop"}: i passaggi dal terzo al settimo si ripetono, segnando solo ciò che è cambiato, finché nulla si muove più.

Le regole applicate in questi passaggi sono volutamente poche e rigide. Un titolo resta sempre con le prime righe di ciò che lo segue. Un paragrafo che finisce con i due punti resta con l’elenco che introduce. Un riquadro a tutta larghezza divide la pagina in fasce, e le colonne di ogni fascia si bilanciano per conto loro, così il testo sopra una tabella larga si legge giù per entrambe le colonne prima di passare sotto di essa. Quando due di queste regole non si possono soddisfare entrambe, vince quella che danneggia meno la pagina, e la scelta si fa ogni volta allo stesso modo.

## Un tasto, passo dopo passo

Conviene vedere che cosa succede quando scrivi una sola lettera in un paragrafo di questo libro. L’editor registra la modifica e il Markdown del capitolo viene analizzato di nuovo, il che costa poco. Ogni blocco tranne quello che hai toccato trova la sua misura in cache; il paragrafo modificato viene ricomposto alla larghezza della sua colonna. L’impaginazione del capitolo viene ricostruita a partire da quelle misure, fuori dal thread principale, e il ciclo gira finché la pagina non si assesta prima che l’anteprima disegni il risultato.

Poiché ogni capitolo viene impaginato per conto suo, in continuità con quelli che lo precedono, il resto del libro non viene toccato a meno che non cambi il numero di pagine del capitolo. Quando cambia, i capitoli successivi vengono reimpaginati in background, e la pagina dell’indice raccoglie i loro nuovi numeri di pagina.

:::callout{type="figures" title="Il motore in cifre" placement="top"}
:::columns{count=3 breaks="3,5"}
**300–600×** più veloce la misura del testo rispetto al reflow del DOM. Pretext misura con le metriche dei font del canvas e semplice aritmetica, ed è questo che permette di ricomporre un intero capitolo tra un tasto e l’altro.

**7 passaggi** trasformano il Markdown in pagine posizionate: strutturazione, misura, collocazione in pagine e colonne, collocazione delle risorse, rifinitura tipografica, bilanciamento delle colonne e ritmo verticale.

**5 iterazioni** al massimo nel ciclo di convergenza, e di solito una o due. Se mai si raggiunge il limite, il motore tiene la migliore impaginazione trovata lungo il percorso, non l’ultima.

**21 lingue** sillabate con i pattern di Liang che TeX usa dal 1983: inglese, spagnolo, francese, tedesco, italiano, portoghese, catalano, olandese, greco, russo e altre undici scritte in cirillico.

**4 output** (canvas, HTML, PDF ed EPUB 3) nascono da un’unica impaginazione, così la pagina che controlli sullo schermo è la pagina che va in stampa.

**0 reflow** della pagina durante l’impaginazione. Tutto si calcola in memoria, in un worker quando chi ospita il motore lo chiede, e lo stesso input dà sempre le stesse pagine.
:::
:::

Il bilanciamento converge segmento per segmento, tra un’apertura di capitolo e l’altra e tra le interruzioni di pagina esplicite. Il risultato è una garanzia che per i libri conta: un capitolo impaginato da solo e lo stesso capitolo dentro l’intero libro escono identici, pagina per pagina.

## L’albero virtuale del documento

:index{term="VDT (albero virtuale del documento)"}Ciò che sopravvive al ciclo è il **VDT**, l’albero virtuale del documento: pagine che contengono colonne, colonne che contengono blocchi, blocchi che contengono righe, ciascuno con il suo riquadro in unità reali, accanto a un elenco piatto di tutti i blocchi per accedervi rapidamente. L’albero è pura geometria (non sa nulla di canvas, HTML, PDF o EPUB) ed è proprio questo che permette a ogni renderer di disegnare un output coerente con gli altri. Ogni riga ricorda anche il tratto di Markdown da cui proviene, ed è così che un clic sulla pagina porta il cursore dell’editor sulla parola giusta.

Le pagine registrano anche a che cosa servono. Una pagina può essere una pagina di testo, un’apertura di capitolo, una pagina di parte o una pagina bianca inserita per arrivare alla parità giusta, ed è questo ruolo che permette a testatine, folio e decorazioni di scegliere dove comparire. Le etichette di pagina (il numero di pagina stampato, nella sua sequenza) si calcolano una sola volta, nell’albero, così il canvas, l’HTML e il PDF concordano senza fare ciascuno il proprio conteggio.

## Fuori dal thread principale

Un’impaginazione può durare più di un tasto premuto, perciò il motore può girare in un Web Worker:index{term="Web Worker"}. Il worker conserva la propria cache di misura tra una costruzione e l’altra e si annulla in modo cooperativo: quando si chiede una nuova costruzione, la precedente si ferma al suo prossimo punto di controllo e vince l’ultima richiesta. La Sandbox impagina ogni vista in questo modo, e i writer PDF ed EPUB hanno worker propri, così l’interfaccia resta reattiva mentre un intero libro viene composto o scritto. Il worker riceve i font come byte e restituisce lo stesso albero di \`buildDocument\`.

:::callout{type="note" title="Nel codice"}
\`buildDocument(content, config)\` restituisce il VDT. \`renderPage\` disegna una pagina su un canvas, \`renderToHtml\` restituisce HTML posizionato e \`renderToPdf\` del pacchetto _postext-pdf_ restituisce i byte di un PDF, anche di un intero libro passato come array di capitoli. \`renderToEpub\` di _postext-epub_ scrive gli stessi capitoli in EPUB 3. \`createLayoutWorker\` di _postext/worker_ costruisce fuori dal thread principale.
:::

:::part{number="II" title="Il mestiere" palette="band=#8f6408"}
3. Comporre la riga
4. La pagina e le sue colonne
5. Figure, tabelle ed elementi flottanti
6. Riquadri, note e segni
7. Libri, parti e testatine
8. Un libro, molte lingue
:::

# Comporre la riga {lead="Un paragrafo si compone tutto insieme, non una riga alla volta. Postext valuta ogni modo possibile di dividerlo, dà un prezzo a spaziature, trattini e parole isolate, e sceglie l’insieme di a capo che costa meno." summary="Divisione ottimale in righe, sillabazione, spaziatura e i difetti che evita"}

La qualità di una pagina si decide prima di tutto nei suoi paragrafi. Un browser va a capo in modo greedy: riempie una riga con tutte le parole che ci stanno, passa oltre, e può solo distribuire lo spazio avanzato dentro ciascuna riga. Postext implementa l’**algoritmo di Knuth-Plass**, il divisore ottimale di righe su cui TeX si basa dal 1981. Valuta ogni modo praticabile di dividere l’intero paragrafo e sceglie quello che minimizza il costo totale, così la spaziatura resta uniforme dalla prima riga all’ultima, e nessuna riga paga per le sue vicine. Una riga può così restare un po’ più lasca di quanto potrebbe, se questo risparmia un trattino o una parola isolata due righe più sotto.

## Scatole, colla e penalità

:index{term="algoritmo di Knuth-Plass"}L’algoritmo vede un paragrafo come una sequenza di tre primitive, disegnate a tutta larghezza nella :ref{id="knuth-plass-model"}:

- Le **scatole** (box) sono parole o parti di parole, con una larghezza fissa
- La **colla** (glue) è lo spazio tra le parole, con una larghezza naturale e una capacità di allungarsi o accorciarsi
- Le **penalità** sono possibili punti di a capo con un costo; una penalità _marcata_ indica un punto di sillabazione e disegna un trattino quando viene usata

Per ogni riga candidata il motore calcola un rapporto di adattamento $r$, cioè quanto la colla deve allungarsi o accorciarsi per riempire la giustezza, e una «bruttezza» (badness) che cresce con il suo cubo, $b = 100\\,|r|^3$. Le righe si dividono in quattro classi di adattamento (strette, normali, lasche e molto lasche) e a ogni a capo si addebitano i suoi demeriti:

$$
d = (1 + b + p)^2
$$

dove $p$ è la penalità dell’a capo. Due righe sillabate di seguito costano 3.000 in più, e un salto di più di una classe di adattamento tra righe vicine costa 100, così l’ottimizzatore preferisce paragrafi la cui tessitura cambia con dolcezza. Se non esiste alcun insieme praticabile di a capo, per esempio in una colonna molto stretta, il motore ripiega sulla divisione greedy, quella di un browser, invece di fallire.

## Perché conta l’intero paragrafo

Prendi un paragrafo la cui prima riga finisce, per caso, subito dopo una parola lunga. Un divisore greedy accetta l’a capo, perché la parola ci sta, e passa oltre. La seconda riga comincia allora con una serie di parole brevi, non riesce a riempirsi del tutto e deve essere allargata; la terza eredita il problema e finisce con un trattino; l’ultima riga si ritrova a contenere una sola parola.

Il divisore ottimale vede l’intera catena. Può decidere di chiudere la prima riga una parola prima, un po’ più lasca di quanto potrebbe essere, perché quella scelta permette alla seconda riga di riempirsi in modo naturale, toglie il trattino dalla terza e porta una seconda parola sull’ultima riga. Il paragrafo nel suo insieme è migliore anche se la sua prima riga, presa da sola, non lo è.

## Sillabazione

:index{term="sillabazione"}La sillabazione usa gli stessi **pattern di Liang** su cui TeX si basa dal 1983, forniti dalla libreria _Hypher_, in ventuno lingue: inglese, spagnolo, francese, tedesco, italiano, portoghese, catalano, olandese, greco e dodici scritte in cirillico, dal russo al mongolo. La lingua del documento si imposta una volta sola, in cima alla configurazione, e serve anche a contrassegnare il PDF per i lettori di schermo. Ogni lingua ha i suoi limiti, in italiano due lettere prima del trattino e due dopo, che \`leftMin\` e \`rightMin\` modificano. Ogni trattino è una penalità marcata di 50 che l’ottimizzatore può accettare o rifiutare, e **Meno trattini**, una scala da 0 a 10, ne alza il prezzo a ogni grado.

La sillabazione agisce sul testo giustificato, dove si guadagna il suo posto, e su quello in bandiera solo quando la configurazione lo chiede. Due occasioni di a capo sono sempre disponibili, qualunque sia l’impostazione: un trattino esplicito tra due lettere è un punto di a capo legittimo, e una parola più larga dell’intera giustezza viene divisa all’ultima sillaba che ci sta, o all’ultimo carattere se necessario.

I trattini facoltativi (soft hyphen) scritti nel testo sono rispettati come punti di a capo, allo stesso prezzo di quelli dei pattern. Il catalano segue le regole dell’Institut d’Estudis Catalans: una parola con la _l·l_ geminata, come _col·lecció_, si divide tra le due _l_, e il trattino prende il posto del punto in alto, _col-_ alla fine di una riga e _lecció_ all’inizio della successiva. Ogni edizione di un libro in più lingue, come questo, va a capo secondo le proprie regole, e dentro un capitolo un passo segnato in un’altra lingua, un \`:::paragraphs{lang=fr}\` o una porzione \`:ltr[…]{lang=de}\`, si divide con il dizionario di quella lingua. Un numero non si divide mai come se fosse una parola.

:index{term="sillabazione!parole intere"}Un dizionario divide un nome come qualsiasi altra parola, _Am-ster-dam_ o _You-Tu-be_. \`hyphenation.exceptions\` elenca le parole che un libro non divide mai, o divide solo dove la voce mette i suoi trattini, come fa \`\\hyphenation\` in TeX. Il pannello Grafica importa un elenco da un file di testo semplice, da un file TeX o da JSON, e la riga di comando ne aggiunge uno per una sola esecuzione con \`--hyphenation-exceptions\`.

## Spaziatura tra le parole e righe in bandiera

Due impostazioni limitano quanto uno spazio può allargarsi o restringersi: \`maxWordSpacing\`, per impostazione predefinita il doppio dello spazio naturale, e \`minWordSpacing\`, 0,6 volte lo spazio naturale. Nel pannello Grafica la prima si chiama **Spaziatura massima tra parole**. Allargare oltre il massimo ha un prezzo più alto di qualunque altro difetto, così il divisore preferisce sillabare, spostare una parola o accettare una riga finale troppo corta piuttosto che aprire un canale di bianco. Alcune righe non si possono riempire affatto (un URL lungo, la coda indivisibile di una voce di elenco) e invece di aprirle con vuoti tre volte più larghi dello spazio naturale, il motore le compone in bandiera, con la spaziatura naturale. L’ultima riga di un paragrafo è sempre in bandiera, tranne quando è troppo piena: allora i suoi spazi si comprimono per farla entrare, esattamente come TeX tratta la colla. Anche una riga che termina con un a capo forzato resta in bandiera, a meno che \`bodyText.justifyHardBreaks\` non la giustifichi, per un libro le cui righe sono state decise altrove.

## Le norme della casa per il paragrafo

Alcuni difetti di un paragrafo sono questione di norme redazionali. Una **scala di trattini** è una serie di righe consecutive che finiscono con un trattino più lunga di quanto la casa ammetta: una nella tradizione spagnola, tre in quella americana. Un’**ultima parola divisa** lascia all’ultima riga solo la fine di una parola. Una **ripetizione** sono due righe consecutive che finiscono, o cominciano, con la stessa parola. E un rimando numerato, o un segno come = o ±, può restare sul bordo di una riga, lontano dalle parole a cui appartiene.

Ogni difetto prende uno di tre valori,:index{term="regole di composizione"} come le regole del :ref{id="columns"}. _Disattivo_ compone le righe come le trova il divisore, _Avvisa_ le compone allo stesso modo ed elenca ogni caso nel pannello Verifiche, ed _Evita_ aggiunge un prezzo ai demeriti del paragrafo, così il divisore lo compone in un altro modo dovunque la spaziatura lo consenta ed elenca solo i casi che ha dovuto tenere. Le regole di una tradizione viaggiano insieme come un progetto grafico a sé, una convenzione di composizione, e il motore ne include cinque.

## Cinese e testi dell’Asia orientale

:index{term="composizione cinese"}Il cinese si scrive senza spazi tra le parole e non si sillaba mai: una riga può finire tra quasi due caratteri qualsiasi. Un paragrafo che contiene più caratteri cinesi, giapponesi o coreani che spazi tra le parole non passa per Knuth-Plass; lo compone una riga dopo l’altra il **compositore CJK**. Ciò che deve rispettare sono le regole di inizio e fine riga: una virgola, un punto o una parentesi chiusa non aprono mai una riga, e una parentesi aperta non ne chiude mai una. Quanto siano rigide dipende dalla regione, che si ricava dalla lingua del documento (\`zh-Hans\` segue lo standard della Cina continentale, GB/T 15834, e \`zh-Hant\` l’uso di Taiwan e Hong Kong) e \`cjk.lineBreak\` ne fissa il livello a mano. Una parola latina o un indirizzo web in mezzo ai caratteri passa intero alla riga successiva, a meno che non sia più largo della riga; allora la parola viene divisa, e l’indirizzo viene spezzato dopo una barra o prima di un punto.

Ogni segno di punteggiatura cinese occupa un quadrato tutto suo, per metà inchiostro e per metà bianco, e quanta parte del bianco un libro conservi è una questione di stile della casa editrice, illustrata nella :ref{id="cjk-composition"}. Taiwan conserva ogni segno a quadrato pieno. Lo stile Kaiming della Cina continentale, predefinito per \`zh-Hans\`, compone virgole, parentesi e virgolette su mezzo quadrato e lascia intero il punto, tranne a fine riga; dove due segni si incontrano, sparisce anche il bianco tra di loro. Lo stile si imposta con \`cjk.punctuationWidth\`, e le due correzioni si attivano con \`cjk.compressAdjacent\` e \`cjk.trimLineStart\`. Le impostazioni \`cjk\`, con la lingua del documento e la direzione di scrittura, si trovano nel gruppo **Sistema di scrittura** del pannello **Grafica**.

Una riga cinese giustificata si riempie in un ordine fisso: prima gli spazi tra le parole occidentali, poi il quarto di em che il motore inserisce tra testo cinese e testo latino (\`cjk.latinSpacing\`; non si digita mai), e per ultimi tutti gli intervalli tra due caratteri, mai all’interno di una parola latina o di un numero. Quando un carattere non può aprire la riga successiva, il compositore prova prima a farlo entrare nella riga togliendo bianco ai segni che vi si trovano già, e solo se non ci riesce porta a capo il carattere che lo precede. Una riga che richiederebbe più di mezzo em tra i suoi caratteri resta corta, e il pannello **Verifiche** la segnala come riga CJK lasciata corta.

Il resto di un libro cinese segue le stesse impostazioni. I modelli di capitolo, i numeri di pagina, gli elenchi e i contatori accettano gli stili di numerazione cinesi, tra cui \`simp-chinese-informal\`, \`trad-chinese-informal\` e \`cjk-decimal\`, così i capitoli possono essere chiamati con i loro ordinali cinesi; figure e tabelle prendono i loro nomi cinesi e sono numerate per capitolo con un trattino. \`cjk.grid\` definisce la gabbia del testo come un numero di caratteri per riga e di righe per pagina, la griglia su cui si progettano i libri cinesi. L’edizione cinese di questa guida è composta in verticale e rilegata a destra, come si sono stampati per secoli i libri cinesi.

\`layout.writingMode: 'vertical-rl'\` compone un libro in verticale. Le righe scorrono dall’alto verso il basso e si susseguono da destra verso sinistra, due colonne diventano due registri sovrapposti sulla pagina, figure e tabelle restano diritte, le parole latine e i numeri lunghi si girano su un fianco, e ogni segno prende la posizione o la forma che ha nel testo verticale: parentesi e virgolette assumono le loro forme verticali, e il punto si sposta in alto a destra nella sua cella nella Cina continentale e resta centrato a Taiwan e a Hong Kong. Un libro così si rilega a destra (\`page.binding\`): la prima pagina sta da sola a sinistra del dorso, e la Sandbox mostra le doppie pagine da destra verso sinistra. Il canvas e il PDF compongono le stesse righe verticali; la vista HTML divide le proprie righe all’altezza della sua pagina, e mette diritto o gira ogni carattere come fanno loro. Per impostazione predefinita \`cjk.uprightDigits\` mette diritto in una sola cella un numero fino a due cifre, e si può portare a tre o quattro; \`:tcy[…]\` fa lo stesso con qualsiasi breve sequenza.

I libri cinesi, poi, segnano il testo in modi di cui la composizione latina non ha bisogno. L’enfasi si indica con un punto accanto a ogni carattere, non con il corsivo, quindi in un documento cinese \`*…*\` mette i punti di enfasi sui caratteri cinesi che contiene, come fa \`:dots[…]\`; \`cjk.emphasis: 'italic'\` mantiene il corsivo. \`:name[…]\` traccia la linea diritta dei nomi propri, \`:book[…]\` segna il titolo di un libro e \`cjk.bookTitleMark\` sceglie come: con le doppie parentesi angolari della Cina continentale o con la linea ondulata di Taiwan e Hong Kong. \`:ruby[…]{rt="…"}\` compone una lettura, il pinyin sopra i caratteri o lo zhuyin a destra di ciascuno, e \`:warichu[…]\` compone una nota su due righe di corpo dimezzato all’interno della riga, che prosegue nella riga o nella pagina successiva quando non ci sta. Nessuno di questi cambia l’interlinea: il pannello **Verifiche** avverte quando punti, linee o letture hanno bisogno di più spazio tra le righe di quanto il paragrafo ne lasci.

## Arabo e testi da destra a sinistra

:index{term="composizione araba"}Arabo, persiano, urdu ed ebraico si scrivono da destra a sinistra, e Postext li compone a partire dallo stesso Markdown e dalla stessa configurazione di qualunque altra lingua. Lo decide la lingua del documento: con \`locale: 'ar'\` le righe cominciano a destra, la prima colonna è quella di destra, il libro è rilegato sul margine destro e le sue doppie pagine si leggono da destra verso sinistra. Il motore impagina una pagina simile come una pagina da sinistra a destra e poi la rispecchia tutta intera, disegnando ogni parola, immagine e formula nel verso giusto, così un progetto grafico pensato per un libro inglese funziona senza modifiche: un’impostazione che nomina un lato si riferisce a un lato del testo, e \`start\` ed \`end\` sono accettati come nomi semplici per indicarlo.

All’interno di una riga, numeri, parole latine e citazioni si leggono comunque da sinistra a destra. L’ordine di quelle sequenze lo decide l’algoritmo bidirezionale di Unicode, implementato per intero; il testo si conserva, si cerca e si copia nell’ordine in cui è stato scritto, e solo il disegno viene riordinato. Parentesi e caporali vengono rispecchiati nelle sequenze da destra a sinistra. Un blocco composto in direzione opposta a quella del libro prende \`{dir=ltr}\` o \`{dir=rtl}\`, e una porzione di testo \`:ltr[…]\` o \`:rtl[…]\`, un isolamento il cui punto finale non vaga più verso l’estremità sbagliata della riga.

Le lettere arabe si legano tra loro, e ciascuna prende la forma che le chiedono le vicine, quindi una parola si misura e si disegna come un’unica stringa sagomata, mai lettera per lettera; il PDF la sagoma con HarfBuzz e riconduce ogni glifo ai suoi caratteri, così il testo copiato e i lettori di schermo ricevono le parole che sono state scritte. Ne seguono tre regole: niente sillabazione, niente spaziatura tra le lettere e nessun taglio all’interno di una parola, che sborda dalla riga e viene segnalata invece di essere divisa. Le righe giustificate si allargano prima negli spazi, poi con la **kashida**, l’allungamento dei legami che un calligrafo traccia tra due lettere unite, inserita solo dove le regole del naskh lo consentono e lasciata fuori dal testo copiato. Il divisore di righe conta quell’allungamento come elasticità, così sceglie i suoi a capo sapendo dove una riga può allargarsi. L’enfasi si compone in grassetto, perché i caratteri arabi non hanno corsivo, e il motore non inclina mai una lettera araba.

I segni vocalici si impilano sopra e sotto le lettere, nell’interlinea, che non cresce mai da sola: il pannello **Verifiche** segnala un paragrafo i cui segni toccherebbero la riga di sopra, con l’interlinea di cui avrebbe bisogno. I numeri generati (folio, numeri di capitolo, di figura e di nota) prendono le cifre della regione, indo-arabe nell’oriente del mondo arabo ed europee nel Maghreb, mentre i numeri che scrive l’autore non vengono mai riscritti. Le poesie classiche si scrivono in \`:::verse\`, un verso per riga con i due emistichi separati da \`||\`: ogni emistichio viene portato a una stessa larghezza, prima con le kashide, così le rime si allineano lungo tutta la poesia. Un verso troppo lungo si compone sfalsato su due righe.

## Enfasi e porzioni di testo

Un paragrafo è raramente una sola porzione di testo. Grassetto, corsivo e grassetto corsivo si compongono con i veri caratteri della famiglia (un corsivo autentico, non un tondo inclinato), ciascuno misurato con le proprie metriche, così una parola in grassetto occupa esattamente lo spazio di cui ha bisogno. Il colore del testo in grassetto, del testo in corsivo e dei rimandi si può impostare separatamente; in questo libro i rimandi a figure e tabelle sono in grassetto nel colore della parte, così si trovano facilmente sulla pagina e nel PDF, dove sono anche link.

Apici e pedici si compongono più piccoli e spostati rispetto alla linea di base senza alterare l’interlinea, e i campioni di colore in linea poggiano sulla linea di base come una lettera. Sono tutti atomici: il divisore di righe può andare a capo prima o dopo di essi ma mai al loro interno, quindi una formula o un campione di colore non finisce mai spezzato su due righe.

Anche i numeri hanno i loro stili.:index{term="stili delle cifre"} Un carattere può disegnare le cifre maiuscole, alte come le capitali, o quelle minuscole, all’antica, che salgono e scendono come le lettere minuscole, e proporzionali o tabulari, tutte della stessa larghezza perché le colonne di numeri si allineino. \`figureStyle\` sceglie tra queste per il testo corrente, uno stile di paragrafo, un livello di titolo, una tabella o una didascalia: cifre minuscole nel testo corrente, dove quelle maiuscole griderebbero, e cifre maiuscole tabulari in una tabella di risultati. Un carattere che non disegna lo stile richiesto mantiene le sue cifre.

## Orfane, vedove e righe corte

:index{term="vedove e orfane"}Un’**orfana** è la prima riga di un paragrafo rimasta sola al piede di una colonna; una **vedova** è la sua ultima riga portata da sola in testa alla colonna successiva. Entrambe spezzano il ritmo della lettura, e la :ref{id="orphan-widow"} le mostra ai due lati di un cambio di colonna. Un terzo difetto, la **riga corta**, è un’ultima riga che contiene una sola parola breve, abbandonata sotto un paragrafo pieno.

Postext dà un prezzo a tutti e tre. Quando un paragrafo attraversa una colonna, il motore confronta tutte le divisioni possibili e fa pagare a ciascuna lo spazio che lascia inutilizzato, un’eventuale orfana e un’eventuale vedova (1.000 per impostazione predefinita, ciascuna), con almeno due righe da entrambe le parti. Una penalità di 1.000 vale quanto dieci righe lasciate vuote. Le righe corte hanno un prezzo all’interno dello stesso divisore di righe, come bruttezza, ogni volta che l’ultima riga è più corta dello spazio di venti caratteri. Quando una riga corta non si può evitare dividendo il paragrafo in un altro modo, il motore può invece comporre il paragrafo con una riga in meno, stringendo gli spazi tra le parole entro il loro minimo e, se serve, la spaziatura tra le lettere di non più di dieci millesimi di em.

## Elenchi

Gli elenchi seguono la stessa disciplina dei paragrafi, con una tipografia tutta loro. Gli elenchi puntati scelgono il carattere del punto elenco, la sua dimensione, il peso e il colore, e la distanza e il rientro sporgente che tengono allineato il testo di ogni voce; gli elenchi numerati scelgono tra numeri arabi, lettere minuscole o maiuscole e numeri romani minuscoli o maiuscoli, con un separatore che si può stilizzare a parte e numeri allineati a destra, così le voci 9 e 10 si allineano. L’annidamento arriva a cinque livelli, ciascuno con i propri rientri e i propri marcatori.

:::callout{type="try"}
Nel pannello **Grafica**, cerca _lasche_ e attiva **Evidenzia le righe lasche**, nel gruppo **Avanzate**. Poi restringi le colonne o aumenta \`maxWordSpacing\` e osserva quali righe il motore è costretto ad aprire, e come l’ottimizzatore le redistribuisce.
:::

## Matematica

:index{term="matematica"}Le formule sono cittadine a pieno titolo. Le espressioni in linea come $e^{i\\pi}+1=0$ scorrono con il testo, composte da MathJax come tracciati vettoriali che restano nitidi a qualsiasi ingrandimento. Quando una formula è più alta di quanto la riga consenta, viene ridotta in modo uniforme perché la griglia della linea di base sopravviva. Le formule in display stanno su righe proprie, centrate nella colonna, con i propri margini, e il testo che segue torna sulla griglia:

$$
\\int_0^{\\infty} e^{-x^2}\\,dx = \\frac{\\sqrt{\\pi}}{2}
$$

Gli stessi tracciati vengono disegnati dal canvas, dalla vista HTML e dal PDF, così le formule coincidono nei tre output e restano vettoriali in stampa.

Il primo di alcuni altri esempi è una serie infinita, la somma degli inversi dei quadrati che Eulero risolse nel 1734. In una formula in display gli estremi della sommatoria si compongono sopra e sotto il simbolo, come in un manuale di analisi, e la frazione del risultato prende la sua dimensione piena invece della forma ridotta usata dentro una riga.

$$
\\sum_{n=1}^{\\infty} \\frac{1}{n^2} = \\frac{\\pi^2}{6}
$$

Le matrici sono un’altra prova comune, perché richiedono che righe e colonne si allineino e che le parentesi crescano fino all’altezza del contenuto. MathJax allunga i delimitatori per abbracciarla, e Postext riserva esattamente lo spazio che il risultato occupa prima di riportare il testo sulla griglia. Il determinante di una matrice due per due si legge così.

$$
\\det \\begin{pmatrix} a & b \\\\ c & d \\end{pmatrix} = ad - bc
$$

La distribuzione normale raccoglie in una sola espressione quasi tutto ciò che rende difficile la composizione matematica: una radice con la sua barra, lettere greche e un’intera frazione dentro un esponente, che deve rimpicciolirsi due volte senza diventare illeggibile.

$$
f(x) = \\frac{1}{\\sigma\\sqrt{2\\pi}}\\, e^{-\\frac{(x-\\mu)^2}{2\\sigma^2}}
$$

Le definizioni per casi chiudono la serie. Una graffa raggruppa i rami della definizione, ciascuno con la sua condizione allineata a destra, e la graffa cresce con il numero dei casi.

$$
|x| = \\begin{cases} x & \\text{if } x \\ge 0 \\\\ -x & \\text{if } x < 0 \\end{cases}
$$

Le formule in linea seguono altre regole, perché devono convivere con le parole che le circondano. Le radici di $ax^2+bx+c=0$ sono $x = \\frac{-b \\pm \\sqrt{b^2-4ac}}{2a}$: il motore misura l’altezza della formula e, quando supera ciò che l’interlinea consente, la riduce solo quanto basta.

# La pagina e le sue colonne {#columns lead="Le pagine sono fisse, le colonne finite, e ogni riga dovrebbe poggiare su un ritmo condiviso in tutta la doppia pagina. Questo capitolo parla della cornice: la geometria della pagina, le strutture a colonne, la griglia della linea di base e il modo di chiudere le colonne alla stessa altezza." summary="Geometria della pagina, colonne, griglia della linea di base e bilanciamento"}

Le colonne sono l’espressione più visibile del progetto editoriale, e il punto in cui le soluzioni fatte in casa cedono per prime. Postext tratta la pagina e le sue colonne come oggetti a pieno titolo, con la propria geometria, il proprio ritmo e le proprie regole per chiudere bene. Tutto ciò che decide si imposta nel pannello Grafica, senza toccare il testo.

## Geometria della pagina

Una pagina comincia dal suo formato. Postext offre come preset i formati abituali di libri e riviste, elencati nella :ref{id="preset-sizes"}, e qualsiasi formato personalizzato in centimetri, millimetri, pollici o punti; questa guida è composta sul formato 21 × 28 cm. I margini possono essere **speculari**, così il margine sinistro diventa quello interno, verso il dorso, e cambia lato su ogni verso. Per la produzione di stampa, la pagina può avere un’abbondanza e i segni di taglio, e un’impostazione in DPI controlla la risoluzione delle misure in pixel.

I numeri di pagina seguono delle sequenze: arabi, romani minuscoli o maiuscoli, alfabetici minuscoli o maiuscoli, ciascuna con il proprio numero di partenza, così un libro può numerare le pagine preliminari i, ii, iii e cominciare il primo capitolo da 1. Il PDF registra le stesse sequenze come etichette di pagina, così il riquadro della pagina di un visualizzatore riporta esattamente ciò che è stampato al piede.

## Giustezza e interlinea

I due numeri che più decidono come si legge una pagina sono la lunghezza delle sue righe e la distanza tra di esse. La configurazione fissa il corpo e l’interlinea del testo in unità reali (questo libro usa 9,4 punti su 13,6) e la larghezza della colonna discende dalla pagina, dai margini, dalla struttura delle colonne e dall’intercolonna. Una riga da 45 a 75 caratteri è l’obiettivo classico; molto più corta e l’occhio salta troppo spesso, molto più lunga e fatica a ritrovare l’inizio della riga successiva. Due colonne su una pagina di 21 cm rientrano comodamente in quell’intervallo, ed è uno dei motivi per cui il formato è così diffuso per riviste e libri tecnici.

L’interlinea è anche l’unità della griglia della linea di base. Ogni distanza verticale che conta (lo spazio sopra e sotto un titolo, intorno a una figura, tra le voci di un elenco) è meglio espressa come un numero intero di righe della griglia, o viene corretta fino a esserlo, così la pagina mantiene un unico ritmo dall’alto in basso. Le righe delle due colonne si fronteggiano così attraverso l’intercolonna e coincidono con quelle sul retro del foglio, e chi guarda il foglio in controluce le vede sovrapposte una all’altra.

## Strutture a colonne

Tre strutture coprono la maggior parte delle pubblicazioni, schematizzate come miniature di pagina nella :ref{id="column-layouts"}:

1. **Una colonna** per romanzi, saggi e letture concentrate
2. **Due colonne** per riviste, rapporti e libri come questo
3. **Una colonna e mezza**, una colonna principale accanto a una colonna laterale più stretta
   - La colonna laterale può contenere testo che continua dalla colonna principale
   - Oppure può essere un **canale per gli elementi flottanti** che accoglie solo figure, tabelle, didascalie e riquadri, come nei libri di testo con una colonna esterna di note e diagrammi

L’intercolonna è configurabile, e al suo interno si può tracciare un filetto facoltativo, con il proprio spessore e il proprio colore. Gli elementi a tutta larghezza (una figura, una tabella, un riquadro) tagliano le colonne: il testo sopra di essi si divide in parti uguali tra le colonne, e le colonne riprendono sotto.

## Titoli

I titoli si configurano livello per livello, fino a sei livelli: carattere, corpo, interlinea, peso, corsivo, maiuscole, colore, allineamento e lo spazio sopra e sotto ciascuno. Un livello può essere numerato con un modello: \`{1}.{2}\` stampa 4.3 per la terza sezione del capitolo 4, e formati come \`{1:I}\` o \`{1:a}\` passano un livello ai numeri romani o alle lettere. Un livello può anche cominciare su una nuova pagina, con la parità che richiede, e occupare tutta la larghezza della pagina invece di una colonna: è questo che fa di un titolo di primo livello un’apertura di capitolo.

I titoli restano con ciò che li segue, così un titolo di sezione non aspetta mai da solo al piede di una colonna. Si agganciano anche alla griglia della linea di base: un titolo più grande del testo prende lo spazio che gli serve, e il testo che lo segue torna sulla griglia, così le colonne ai due lati dell’intercolonna continuano a fronteggiarsi riga per riga.

## La griglia della linea di base

:index{term="griglia della linea di base"}I libri professionali allineano la prima linea di base di ogni colonna a un ritmo verticale comune, e ogni riga successiva cade sulla stessa griglia, così le righe si fronteggiano attraverso l’intercolonna. Postext aggancia il testo a una griglia della linea di base ricavata dall’interlinea del testo corrente, come illustra la :ref{id="baseline-grid"}. Gli elementi che interrompono la griglia (un titolo più grande del testo, una figura, una formula in display) sono seguiti dallo spazio necessario a riportarvi la riga successiva. Mentre lavori, la griglia si può mostrare in sovrimpressione, dovunque ci sia testo.

Dove comincia un blocco è una questione del suo stile. Con \`snapTopToGrid\`, un titolo, un paragrafo, un riquadro, un elenco, una formula in display o una figura nel testo si apre sulla riga successiva della griglia, comunque sia finito il blocco precedente. Un titolo messo fuori griglia di proposito, al suo corpo e alla sua spaziatura esatti, può prendere invece \`regainGrid\`: il testo sotto di esso torna subito sulla griglia, invece di restarne fuori fino al blocco successivo che vi si aggancia. Per i titoli \`snapTopToGrid\` è spento in partenza.

## Chiudere le colonne alla stessa altezza

Quando una pagina finisce in mezzo al testo, le sue colonne dovrebbero finire alla stessa altezza. È il **bilanciamento delle colonne**:index{term="bilanciamento delle colonne"}, ed è più difficile di quanto sembri: le righe avanzano per passi interi della griglia, le figure non si possono spezzare, i titoli devono restare con il loro testo e i paragrafi non devono lasciare orfane. Postext pareggia una colonna corta con tre leve, usate in ordine di preferenza e disegnate nella :ref{id="column-balancing"}:

1. **Lo spazio sopra i titoli**, una riga intera della griglia alla volta, distribuito secondo l’importanza e mai in testa a una colonna
2. **Una riga dopo la fine di un elenco**
3. **Paragrafi più lenti**: un paragrafo composto con una riga in più, la _looseness_ di TeX, accettata solo se nessuna delle sue righe si allarga oltre il limite della spaziatura tra le parole; se aiuta, un tocco di spaziatura tra le lettere, al massimo dieci millesimi di em

Ogni correzione si verifica reimpaginando la pagina, fino a otto volte, e vince il risultato migliore. Se la colonna ha più titoli, le righe si dividono tra loro, e un titolo di secondo livello ne riceve più di uno di terzo. Un titolo prende al massimo due righe prima che il motore provi la leva successiva, e al massimo quattro in tutto, quando le altre leve non hanno più nulla da dare. Un paragrafo composto con una riga in più conserva le parole e allarga solo gli spazi, perciò un paragrafo breve, con pochi spazi da allargare, viene scelto di rado. Alcune colonne vengono lasciate stare di proposito: l’ultima colonna prima di un’interruzione di pagina forzata o di un’apertura di capitolo, l’ultima pagina del documento, una colonna in cui non c’è niente da allargare. Due regole affini pareggiano le colonne finali di un capitolo, e le colonne sopra un riquadro a tutta larghezza che si sposta o si divide.

## Fasce e riquadri a tutta larghezza

Una pagina non è sempre un’unica serie di colonne dall’alto in basso. Una figura, una tabella o un riquadro a tutta larghezza la taglia in **fasce**:index{term="fasce"}: il testo sopra il riquadro riempie le sue colonne come una fascia a sé, il riquadro attraversa la pagina, e le colonne ricominciano sotto di esso. Ogni fascia si bilancia per conto suo, così il lettore scende lungo la prima colonna e risale in testa alla seconda prima di oltrepassare il riquadro, come in un quotidiano. Quando una fascia finirebbe in modo irregolare, un **limite di fascia** accorcia le sue colonne allo stesso numero di righe, e il testo che non ci sta più prosegue sotto.

Le colonne finali di un capitolo ricevono lo stesso trattamento. Invece di lasciare l’ultima pagina con una colonna piena e una quasi vuota, un limite finale divide tra loro le righe rimaste, e le leve del bilanciamento fanno il resto. Le interruzioni di colonna esplicite sono rispettate: \`:::columnbreak\` chiude una colonna dove l’autore la vuole chiusa, e il bilanciamento lascia stare il piede di quella colonna. Nessuna di queste leve tocca il testo: aggiungono spazio o allungano un paragrafo di una riga. Le leve si provano nello stesso ordine su ogni pagina, così due impaginazioni dello stesso capitolo finiscono allo stesso modo, ogni volta che le si ripete.

:::callout{type="try"}
Nel pannello **Grafica**, apri **Titoli e indice** e disattiva **Bilancia le colonne**. Guarda il piede delle colonne di questo capitolo, poi riattivalo e osserva quale leva ha usato il motore su ogni pagina.
:::

## Regole che scegli tu

Alcune decisioni sono questioni di stile della casa più che di giusto e sbagliato, e la configurazione le lascia al libro. Un breve elenco di tre voci può dividersi tra due colonne? Una figura può flottare su un’apertura di capitolo? Ognuna di queste **regole di composizione** prende uno di tre valori.:index{term="regole di composizione"} :chip[allow]{style="state"} lascia che il motore lo faccia, :chip[warn]{style="state"} lascia che succeda e aggiunge una voce al pannello Verifiche, e :chip[avoid]{style="state"} fa cambiare la pagina al motore perché non succeda mai: l’elenco intero passa oltre insieme alla frase che lo introduce, l’elemento flottante aspetta la pagina dopo l’apertura. Una regola impostata su warn è il modo in cui un redattore scopre quante volte un libro la violerebbe, prima di decidere. Entrambe le regole partono da allow, così una configurazione che non le nomina compone le sue pagine come ha sempre fatto, e un elenco breve vuol dire fino a tre voci, a meno che la configurazione non indichi un altro numero.

# Figure, tabelle ed elementi flottanti {lead="Un rimando è una promessa, non una posizione. Cita una figura e Postext le trova una casa: il primo spazio libero dopo la citazione, numerata nell’ordine di lettura, con la sua didascalia, mai prima delle parole che la chiamano." summary="Dove finiscono le risorse, come si numerano, tabelle che si dividono"}

Tutto ciò che non è testo che scorre (immagini, diagrammi SVG, tabelle) è una **risorsa**. Le risorse si dichiarano fuori dal testo, ciascuna con un id, un tipo, una didascalia e le sue preferenze di collocazione, e il Markdown si limita a citarle.

## Basta una citazione

:index{term="elementi flottanti"}Scrivere \`:ref{id="…"}\` in una frase fa due cose: stampa l’etichetta della risorsa e, la prima volta, _incorpora_ la risorsa, che poi flotta nel primo spazio libero dopo il rimando. Gli spazi si provano in ordine, come mostra la :ref{id="float-slots"}: il piede della colonna che contiene il rimando, poi la testa e il piede della prossima colonna libera, poi una fascia nella pagina successiva.

Poche regole tengono in riga gli elementi flottanti:

- Un elemento flottante non finisce mai prima del suo rimando e non viene mai rimpicciolito per entrare
- Gli elementi flottanti di una stessa sequenza di numerazione mantengono il loro ordine, così la figura 12 non compare mai prima della figura 11
- Gli elementi flottanti che si incontrano al piede di una stessa colonna stanno nell’ordine di lettura, il primo più in alto
- Gli elementi flottanti non escono mai dal loro capitolo: aperture di capitolo, pagine di parte e fine del documento sono barriere, e un capitolo nuovo comincia senza figure in sospeso
- Un elemento flottante che lascerebbe meno di tre righe di testo su una pagina nuova aspetta la successiva, e intanto il testo che lo segue riempie la pagina in cui l’elemento è citato
- Le fasce di testa e di piede sono allineate alla griglia della linea di base, e la didascalia di un elemento flottante al piede condivide la linea di base dell’ultima riga di testo, così il piede della figura e quello del testo accanto stanno alla stessa altezza

## Collocazione

Ogni risorsa può indicare dove preferisce andare, e ogni tipo di risorsa ha un valore predefinito; i campi sono raccolti nella :ref{id="placement-options"}. Una risorsa può anche essere inserita in linea in un punto preciso, quando la sua posizione è _qui_. La sua larghezza è una frazione del suo spazio o una misura, come 80 mm. E una tabella o una figura troppo larga per la pagina si può ruotare di un quarto di giro, in un senso o nell’altro: occupa allora una pagina tutta sua, allineata al dorso e dimensionata sull’altezza della pagina. Con \`span\` impostato su \`page\`, invece, una risorsa attraversa tutte le colonne e taglia la pagina in due fasce.

## Tavole a tutta pagina

Un’immagine può anche essere una **tavola**:index{term="tavole"}: sola su una pagina nuova dopo il suo richiamo, alla dimensione più grande che la gabbia del testo contiene insieme alla didascalia, mentre il testo prosegue prima e dopo di essa. Estesa al rifilo o all’abbondanza, la tavola copre l’intera pagina, senza margini, testatine né folio, come un libro d’arte stampa un dipinto.

## Numeri ed etichette

I tipi di risorsa definiscono le proprie sequenze di numerazione. Figure e tabelle sono predefinite e localizzate nella lingua del documento; un tipo può aggiungere un prefisso, un’etichetta breve, un modello come \`{h1}.{n}\` per numeri relativi al capitolo (la figura 5.2 è la seconda figura del capitolo 5), una regola di azzeramento e un formato del contatore. I numeri seguono il **primo rimando nell’ordine di lettura**: inserisci una citazione precedente e tutti i numeri successivi si spostano.

## Tipi su misura

Una configurazione può dichiarare tutti i tipi di risorsa che una pubblicazione usa (mappe, tavole, riquadri, grafici, documenti), ciascuno con un nome singolare e uno plurale, un’etichetta breve per i rimandi, un prefisso per le didascalie e una propria sequenza di numerazione. Ogni tipo può anche avere la propria collocazione predefinita e uno stile di didascalia tutto suo.

## Tabelle

:index{term="tabelle"}Le tabelle portano con sé il loro modello: righe di celle con estensioni su più colonne e su più righe, righe di intestazione, allineamento e larghezze relative delle colonne. Le celle accettano Markdown in linea, paragrafi ed elenchi semplici, un riempimento proprio (i quattro colori delle parti di questo libro sono :swatch{color="#2b4acb"} blu, :swatch{color="#8f6408"} oro antico, :swatch{color="#1f7a6d"} verde petrolio e :swatch{color="#c0452f"} vermiglione) e perfino un’immagine. Le tabelle si stilizzano una volta sola, per tutto il documento: tipografia del corpo e dell’intestazione, riempimento dell’intestazione, filetti a griglia, solo orizzontali, solo esterni o nessuno. Uno stile di tabella può sillabare le sue celle, e l’editor delle tabelle scambia righe e colonne con un solo pulsante.

Una tabella più alta della pagina si divide su più pagine. Le sue righe di intestazione si ripetono su ogni parte, la didascalia di ogni continuazione riceve il suffisso _(segue)_, un’indicazione _Continua_ chiude ogni parte tranne l’ultima, e nessuna divisione taglia mai una cella estesa su più righe. L’impostazione \`overflow\` dello stile di tabella può invece tagliarla al piede della pagina o nasconderla.

## Figure accanto al testo

In un’impaginazione a una colonna e mezza la cui colonna laterale contiene solo elementi flottanti, le risorse possono stare accanto al testo invece che al suo interno. Una figura con estensione _side_ si impila nella colonna laterale accanto al paragrafo che la cita; un riquadro può fare lo stesso. Una figura larga può anche tenere la didascalia accanto a sé, nella colonna laterale.

## Il testo intorno alle figure

:index{term="scontorno"}Un’immagine o un riquadro più stretti della colonna possono stare su un suo lato, con il testo che scorre accanto e torna alla giustezza piena sotto di essi. Un disegno scontornato può andare oltre: con uno scontorno a **contorno** ogni riga si compone corta quanto è largo il disegno alla sua altezza, così il testo segue la sagoma e non il riquadro.

## Zone sicure

Una fotografia di rado ha bisogno di tutta sé stessa. Un’immagine può segnare la sua **zona sicura**:index{term="zona sicura"}, il rettangolo che contiene ciò che conta, e il motore può allora ritagliarla in qualsiasi punto tra l’immagine intera e quel rettangolo, mantenendone la larghezza. Usa questa libertà per far entrare un’immagine più alta della pagina e per bilanciare le colonne, facendola crescere di righe intere fino al piede di una colonna corta. Un’immagine si può anche ritagliare a mano, in ogni output, e la zona sicura si legge allora dentro il ritaglio.

## Didascalie e crediti

Una didascalia è il prefisso del tipo, il numero e il testo della didascalia, che accetta Markdown in linea e rimandi propri. Le didascalie stanno sopra o sotto la loro risorsa, facoltativamente su una barra colorata, nel carattere e nel corpo dello stile delle didascalie. Una risorsa può anche portare una nota: una riga di credito o di fonte, più piccola, composta sotto di essa. Didascalie e note hanno un’interlinea propria e si possono sillabare come il testo corrente.

## Figure vettoriali

I diagrammi SVG si disegnano come vettori dappertutto. Il PDF converte il sottoinsieme comune di SVG (forme, tracciati, gruppi, tracciati di ritaglio, riempimenti e contorni a tinta piatta, opacità e testo) in operazioni di disegno native, e rasterizza a 600 dpi tutto ciò che va oltre.

Tre figure composte qui lo dimostrano. Il rosone della :ref{id="vector-rosette"} è fatto di curve di Bézier, contorni sottilissimi e una riga di microtesto alta due punti e mezzo; il grafico della :ref{id="vector-chart"} combina un’area piena, una linea tratteggiata ed etichette di testo; e la :ref{id="vector-clip"} usa un tracciato di ritaglio, un gruppo disegnato con trasparenza e una forma riusata cinque volte. Ingrandite nel PDF, i loro bordi restano nitidi come il testo, e le etichette del grafico si possono selezionare e cercare.

Il testo dentro un SVG resta testo. Nel PDF è composto con font veri e si può selezionare e cercare, e nella Sandbox si può modificare sul posto: il pannello Risorse apre la sorgente del diagramma con solo il testo modificabile, così un’etichetta si può correggere o tradurre senza aprire un programma di disegno. I diagrammi di questo libro sono generati per ogni lingua, così ogni edizione ne legge le etichette nella propria. Il motore incorpora in ogni diagramma i caratteri che le sue etichette richiedono, così non ripiegano su un font di sistema, e l’inchiostro unico di \`diagramStyle\` può ricolorarli tutti con le tinte di un solo inchiostro.

:::callout{type="try"}
Fai clic sulla didascalia di una figura qualsiasi nel canvas, cambia la sua collocazione nel pannello Risorse da _auto_ a _top_ e guardala spostarsi.
:::

## Video

:index{term="video"}Un video è una risorsa come le altre. Si cita, ha una numerazione propria (Video 1.1 accanto a Figura 1.1) e flotta nel primo spazio libero come una figura. Può venire da YouTube o Vimeo, da un file conservato nel libro o da un indirizzo web.

In stampa compare la sua copertina, un fotogramma scelto, con un segno di riproduzione e un codice QR che apre il video; nel PDF la copertina è anche un link. La vista HTML e l’EPUB lo riproducono, tranne i video di YouTube, Vimeo e HLS, a cui un e-book può solo rimandare con un link. I video di questo libro, come il :ref{id="postext-showreel"}, sono stream HLS.

# Riquadri, note e segni {#boxes lead="Intorno al testo corrente un libro tiene un secondo strato: riquadri che mettono da parte un approfondimento, note al piede della colonna, piccoli segni dentro la riga e un indice che ricorda ogni pagina. Ciascuno si scrive nel Markdown e lo disegna la configurazione." summary="Riquadri, riquadri annidati e flottanti, chip, note a piè di pagina e indice analitico"}

Il testo corrente è solo una parte di ciò che chi legge incontra su una pagina.

## Riquadri

:index{term="riquadri"}\`:::callout\` compone un riquadro con un titolo facoltativo, in uno degli stili che la configurazione definisce. Questo libro ne definisce cinque: i riquadri _Provalo_ che ti mandano alla Sandbox, le note tecniche, le citazioni in evidenza composte in corsivo da titolo, il pannello scuro a tutta larghezza con i numeri chiave e, nuovo in questo capitolo, un approfondimento a margine segnato da un filetto. Uno stile decide lo sfondo, il bordo, gli angoli, un’icona o un marcatore, la tipografia e dove va il riquadro: nel flusso, in testa o al piede di una colonna, a tutta pagina o nella colonna laterale.

Un riquadro lungo può dividersi tra i suoi paragrafi, o perfino tra le sue righe, tenendone almeno due da ciascuna parte; la continuazione omette il titolo. Dentro un riquadro, \`:::columns\` compone il contenuto in colonne bilanciate, come il pannello di numeri nel :ref{id="engine"}.

Gli attributi di un riquadro possono scavalcarne lo stile per quel solo riquadro: un \`title\`, un \`placement\`, uno \`span\` di colonna, di pagina o laterale, e un \`label\` stampato in una linguetta nell’angolo superiore. Uno stile può anche comporre i paragrafi dei suoi riquadri con un rientro sporgente, così le note sotto un listino o una legenda numerata lasciano sporgere i loro segni davanti al testo.

## Riquadri dentro riquadri

:index{term="riquadri!annidati"}Un riquadro può contenerne un altro. Il riquadro interno si apre dentro quello esterno e si chiude prima di esso, e ogni \`:::\` da solo chiude il riquadro più interno ancora aperto. Il riquadro interno prende la larghezza del genitore, meno la sua spaziatura interna, e conserva il proprio stile, così una nota tecnica può contenere un riquadro _Provalo_ senza che nessuno dei due perda i suoi colori. Un riquadro annidato scorre sempre dentro il genitore, perciò il suo \`placement\` e il suo \`span\` vengono ignorati.

:::callout{type="note" title="Due riquadri, un blocco"}
Il riquadro esterno è una nota tecnica. Resta unito a ciò che contiene, così il motore colloca i due come un solo blocco.

:::callout{type="try"}
Apri il pannello Testo su questo capitolo e cancella la riga che chiude il riquadro interno. Il riquadro esterno ora finisce dove finisce il capitolo, e il pannello Verifiche lo segnala.
:::

Il riquadro esterno continua dopo quello interno, nel suo stile.
:::

## Riquadri che flottano

Di solito un riquadro sta dove è scritto, tra i paragrafi che lo circondano. Con un \`placement\` _top_ o _bottom_, un riquadro flotta come una figura in testa o al piede della prima colonna che abbia posto per lui, e il testo che lo segue nel Markdown riempie la pagina sopra o sotto. Il riquadro sotto questo paragrafo è stato scritto qui, a metà della sezione, e composto al piede di una colonna. Come una figura, non finisce mai prima del punto in cui è scritto e non esce dal suo capitolo.

:::callout{type="aside" placement="bottom" title="Dove finisce un riquadro flottante"}
Nel primo spazio libero a partire dal punto in cui è scritto, la stessa regola che segue una figura.
:::

## Marcatori e riquadri disegnati

Uno stile può disegnare un **marcatore** fuori dal riquadro, in una stretta colonna tutta sua accanto a esso: un’icona, un glifo, una forma o un’immagine delle risorse, con un filetto che scende per tutta l’altezza del riquadro. L’approfondimento flottato dalla sezione precedente ne usa uno: un punto oro antico sopra un filetto dello stesso colore. Il marcatore e il riquadro si possono centrare l’uno sull’altro o allineare in alto, e l’insieme è alto quanto il più alto dei due.

Dove un marcatore non basta, uno stile può disegnare l’intero riquadro con una **grafica**, gli stessi slot di testo, riquadri, filetti e immagini che disegnano le aperture di capitolo di questo libro. Il testo del riquadro diventa un elemento tra gli altri. Un riquadro disegnato così non si divide mai.

## Segni dentro la riga

:index{term="chip"}Alcuni contenuti sono più piccoli di un riquadro. \`:chip[…]\` mette una parola in un piccolo riquadro arrotondato che scorre con il testo, per tasti, stati ed etichette: un’impostazione che può valere :chip[allow]{style="state"}, :chip[warn]{style="state"} o :chip[avoid]{style="state"}, o un tasto come :chip[Esc]. Lo stile di un chip, con il suo colore e il suo bordo, si definisce una volta nella configurazione e si richiama per nome.

I campioni di colore sono un secondo tipo. Scritto \`:swatch{color="#c0452f"}\`, un campione compone dentro la riga un quadratino di quel colore, :swatch{color="#c0452f"} come questo. Il colore si scrive in esadecimale, e il quadratino poggia sulla linea di base come una lettera.

## Note a piè di pagina

:index{term="note a piè di pagina"}Una nota si richiama con \`[^id]\` subito dopo la parola o la punteggiatura a cui si riferisce,[^first-note] e si scrive in qualsiasi punto del capitolo, come un paragrafo che comincia con \`[^id]:\`. Le note sono numerate nell’ordine del loro primo richiamo, ripartendo da uno in ogni capitolo; \`footnotes.numbering\` può numerarle di seguito per tutto il libro o farle ripartire a ogni pagina. Le note si impilano dal piede della colonna, fuori dalla griglia, e il testo sopra di esse resta sulla griglia.

[^first-note]: Questa è una nota, scritta più in basso nel Markdown come paragrafo a sé.

Una nota si compone al piede della colonna che contiene la riga in cui è richiamata, sotto un breve filetto, e la riga e la sua nota stanno sempre nella stessa colonna: quando la nota non ci sta, la riga si sposta insieme a lei.[^second-note] In una pagina a due colonne, quindi, ogni colonna raccoglie al piede le note dei propri richiami, sotto il proprio filetto. \`footnotes.placement: 'chapterEnd'\` raccoglie invece le note di un capitolo dopo il suo ultimo blocco.

[^second-note]: Il motore bilancia la colonna contando anche le righe della nota, così anche una pagina con note chiude le colonne alla stessa altezza.

## Un indice analitico in fondo al libro

:index{term="indice analitico"}L’indice analitico si scrive là dove il testo tratta ciascuna voce. \`:index[anemia]\` stampa la parola e la registra; \`:index{term="Cuore!valvole"}\` non stampa nulla e registra la pagina sotto una sottovoce. Un flag \`main\` mette la pagina in grassetto, \`range="start"\` e \`range="end"\` delimitano una trattazione che si estende su più pagine, e \`see\` e \`seealso\` scrivono i rinvii. \`:::index\` stampa l’indice nel punto in cui si trova, di solito sotto un titolo il cui stile lo compone su due colonne.

Il motore legge la pagina di ogni marca dopo l’impaginazione, così i numeri seguono il testo. Le voci seguono l’ordine alfabetico della lingua del documento, le pagine consecutive si uniscono in un intervallo e ogni numero è un link nel PDF. Il numero della trattazione principale va in grassetto.

# Libri, parti e testatine {lead="Un libro è più dei suoi capitoli: una copertina, un indice che si aggiorna da sé, pagine di parte, aperture che annunciano ogni capitolo e testatine che sanno dove si trova il lettore. Tutto questo è configurazione." summary="Capitoli, stili dei titoli, slot grafici, parti, indice e numeri di pagina"}

Questa guida è un libro di ventuno capitoli, e ogni capitolo è un documento Markdown a sé. Un progetto nella Sandbox è sempre un libro: configurazione, risorse e font sono condivisi, e i capitoli si susseguono, come mostra la :ref{id="book-anatomy"}. Il selettore in cima al pannello Testo passa da un capitolo all’altro.

## I capitoli fanno un libro

Ogni capitolo viene impaginato per conto suo, _in continuità_ con i capitoli che lo precedono: ne eredita il numero di pagine e la parità della pagina, i contatori dei capitoli e delle figure, la parte aperta e le testatine. È per questo che le figure di questo capitolo sono numerate da 7.1, e per questo modificare un capitolo non costringe mai il motore a ricomporre l’intero libro.

## Che cosa eredita un capitolo

La continuazione che un capitolo riceve è piccola e precisa. Porta il numero di pagine e la parità della pagina successiva, così un’apertura che deve cadere su un verso sa se le serve una pagina bianca prima. Porta i contatori dei capitoli, delle risorse e delle etichette di pagina, e la parte aperta, con il suo titolo, la sua palette e il suo stile. E porta lo schema del libro, così un indice nel secondo capitolo può stampare la pagina in cui comincia il decimo.

## Stili dei titoli

Un titolo può avere degli attributi, scritti tra graffe alla fine della sua riga. Il più potente è lo **stile**: \`{style="cover"}\` applica uno stile di titolo con nome, che cambia la tipografia e la grafica del titolo e, per la sezione che il titolo apre, può cambiare le testatine, i margini della pagina, la disposizione delle colonne, la tipografia del testo e la palette. Uno stile può anche lasciare i suoi titoli senza numero, così una prefazione non sposta i numeri dei capitoli, e tenerli fuori dall’indice. Lo stile _cover_ di questo libro, per esempio, toglie le testatine e disegna la copertina a piena pagina.

## Stili di capitolo

Un libro i cui capitoli non hanno tutti lo stesso aspetto, con le appendici su due colonne più strette, un glossario con testatine proprie o una parte stampata in un altro colore, dichiara degli **stili di capitolo**:index{term="stili di capitolo"}. Ognuno è un nome e le impostazioni che cambia. Un capitolo ne prende uno con una riga \`chapterStyle:\` nella sua intestazione YAML, o dal suo menu nel pannello Capitoli, e \`:::part{style="…"}\` compone in uno stile ogni capitolo di una parte, fino alla parte successiva. Questa guida non ne ha bisogno, perché le sue parti differiscono solo nel colore, che dà loro una palette. Ciò che lo stile non nomina resta del libro, e ciò che tutto il libro condivide, il formato, la lingua e la rilegatura, nessuno stile lo può cambiare. Numeri di pagina, contatori e note proseguono in un capitolo con uno stile come in qualsiasi altro.

Nel pannello Grafica, una barra in alto sceglie che cosa modifica il pannello: il libro o uno dei suoi stili. Mentre è scelto uno stile, il pannello lo mostra sopra il libro, ogni campo che lo stile cambia porta un segno, e ciò che modifichi resta nello stile come differenza rispetto al libro.

Uno stile incontra gli altri strati del libro in un ordine fisso: prima le impostazioni del libro, sopra di esse lo stile del capitolo, e sopra entrambi lo \`{style}\` di un titolo per la sezione che apre, così un’appendice su colonne più strette può ancora aprirsi con uno stile di titolo tutto suo. Il \`chapterStyle:\` di un capitolo prevale su quello della sua parte, e uno stile che il libro non dichiara viene segnalato nel pannello Verifiche e lascia il capitolo nelle impostazioni del libro, invece che in un’ipotesi. In un libro in più lingue gli stili stanno nello strato che il pannello modifica, le impostazioni di tutte le lingue o l’edizione a schermo, così un’edizione può comporre a modo suo le proprie appendici.

:::callout{type="note" title="Appendici in uno stile tutto loro"}
1. Nel pannello Grafica, premi **+** sulla barra degli stili di capitolo e chiama lo stile _Appendice_
2. Con lo stile scelto, imposta due colonne e un corpo più piccolo; il libro mantiene i suoi
3. Nel pannello Capitoli, scegli _Appendice_ dal menu di ogni appendice, oppure apri la loro parte con \`:::part{title="Appendici" style="…"}\` e l’id dello stile
:::

Ogni output compone un capitolo con uno stile come fa il canvas: il PDF, i due tipi di EPUB e la vista HTML del libro intero. Il documento Word impaginato fa di ogni capitolo una sezione con i margini, le colonne e i numeri di pagina del suo stile, e dà agli stili di Word che lo stile del capitolo cambia versioni proprie, che portano il suo nome, come _Normal (Appendice)_; un viaggio di andata e ritorno in Word riporta le righe \`chapterStyle:\` e \`:::part\` com’erano.

## Uno sguardo alla configurazione di questo libro

La copertina è il titolo di primo livello del primo capitolo, con lo stile _cover_. Lo stile toglie le testatine e disegna una grafica a piena pagina: un riquadro che riempie l’abbondanza con il colore notte, l’illustrazione di copertina, un occhiello in maiuscole dorate, il titolo preso dal front matter in Fraunces a 88 punti, un breve filetto dorato, il sottotitolo in Lora corsivo e una riga di crediti al piede.

Le aperture di capitolo sono una grafica del primo livello di titolo. Il numero del capitolo è stampato in grande sul bordo esterno, l’occhiello unisce la parola _Capitolo_, il numero e il titolo della parte, e sotto un breve filetto bianco vengono il titolo e l’introduzione del capitolo, presa dall’attributo \`lead\` del titolo. L’attributo \`summary\` dello stesso titolo è ciò che la pagina dell’indice stampa sotto ogni voce.

## Slot grafici

:index{term="slot grafici"}Testatine, piè di pagina, aperture di capitolo e pagine di parte sono disegnati da **slot grafici**: piccole composizioni libere di testo, filetti, riquadri e immagini. Ogni elemento è ancorato alla pagina, all’abbondanza, alla gabbia del testo o a un altro elemento, con scostamenti e dimensioni in unità reali, e il suo testo può contenere **segnaposto** come \`{pageNumber}\`, \`{chapterTitle}\`, \`{partTitle}\` o qualsiasi attributo del titolo, come il \`{attr.lead}\` che compone l’introduzione sulla fascia di questo capitolo.

Le testatine sono un normale slot grafico con elementi filtrati per parità e ruolo. Sui versi di questo libro, il folio nel colore della parte e il titolo del libro stanno sul bordo esterno; sui recti, il titolo del capitolo e il folio. Anche la pagina nel colore della parte che sta di fronte a ogni pagina di parte è un elemento grafico, mostrato solo sui versi bianchi.

## Progetti grafici

Un **progetto grafico** è l’aspetto di un libro e niente di ciò che dice:index{term="progetti grafici"}: la pagina, i caratteri e i loro stili, i colori, le testatine e le impostazioni di stampa, senza il testo, le immagini o la lingua. La galleria **Progetti grafici** del pannello Grafica contiene i progetti che hai salvato, i quattro che porta la Sandbox, un romanzo, un manuale tecnico, una rivista a due colonne e un libro a due colori, le cinque convenzioni di composizione e il progetto di ogni libro di esempio, ciascuno con un disegno della sua pagina e i gruppi che contiene. Un progetto si taglia lungo i sedici gruppi del pannello Grafica, dalla pagina e dal sistema di scrittura alle testatine, all’esportazione e a Folio, e ogni passo sceglie quali gruppi prendere: i caratteri di un libro con la pagina di un altro, o solo i suoi riquadri. La lingua, la direzione del testo, le cifre, i tipi di risorsa e le verifiche appartengono al libro nel suo insieme e non viaggiano mai con un progetto.

**Prova** compone il libro nel progetto e propone di tenerlo o di scartarlo; scartandolo torna solo ciò che il progetto aveva sostituito, e gli stili con nome si fondono per id, così il libro conserva quelli che il progetto non definisce. Prima che tu lo tenga, la barra elenca gli stili nominati dal testo, di paragrafo, di titolo, di riquadro, di chip, di carattere, di evidenziazione e di tabella, che il progetto non definisce, così un libro non perde senza accorgersene l’aspetto dei suoi riquadri. Provare, tenere e scartare sono passi della cronologia, annullabili come qualsiasi modifica, e una prova appartiene al libro su cui è cominciata. Un libro in più lingue prende un progetto nelle sue impostazioni generali, e ogni lingua conserva le proprie. Un agente che lavora nella Sandbox ha la stessa galleria tra i suoi strumenti: elenca i progetti, ne prova uno, lo tiene o lo scarta e salva il proprio.

:::callout{type="try"}
Apri **Progetti grafici** nel pannello Grafica, scegli _Romanzo_ e premi **Prova**. Guarda qualche pagina di questa guida nella sua unica colonna, poi premi **Scarta**: il libro torna com’era.
:::

Le norme della casa per il paragrafo sono una parte del progetto a sé, e le regole di una tradizione viaggiano insieme come una **convenzione di composizione**:index{term="convenzioni di composizione"}. Postext ne porta cinque, spagnola, inglese americana e britannica, francese e tedesca, ciascuna con le sole impostazioni che la sua tradizione mette per iscritto; quella spagnola evita le scale di più di una riga, le ultime parole divise e le ripetizioni, e non porta mai una parola divisa nella colonna successiva. Una convenzione contiene solo il gruppo Composizione, così lascia i caratteri come sono. Il pannello Grafica propone quella della lingua del libro, e la riga di comando ne applica una con \`--composition\`.

Un progetto può anche diventare uno stile di capitolo, e viaggia come file: un .postext senza capitoli, con i font e il profilo colore che nomina, tranne i font la cui licenza lo vieta, che la riga di comando legge con \`--design\`. È così che una casa editrice mantiene il suo aspetto da un titolo all’altro: il progetto di un libro finito, salvato con i gruppi che scegli, avvia ogni nuovo manoscritto, e una tipografia, un grafico freelance o uno script compongono il libro successivo allo stesso modo. Lo stesso progetto dà sempre lo stesso file, così un progetto tenuto sotto controllo di versione cambia solo quando cambiano le sue impostazioni.

## Parti e palette

:index{term="parti"}\`:::part\` apre una pagina di parte: una pagina a sé, che comincia con la parità chiesta dalla configurazione, disegnata dalla grafica delle parti e seguita da un corpo, di solito l’elenco dei suoi capitoli.

In questo libro ogni parte si apre su una doppia pagina: un verso nel colore della parte a sinistra, la pagina di parte a destra. Le parti cominciano con la parità _sempre dispari_, che mette un foglio bianco prima di ogni pagina di parte, così la pagina di parte cade sempre su un recto.

Una parte può anche ricolorare il libro. I colori della configurazione si possono collegare a voci con nome della **palette**:index{term="palette"}, e l’attributo \`palette\` di una parte sostituisce quelle voci fino alla parte successiva. Questo libro definisce una voce, il _colore della parte_, e ogni parte lo imposta. Una parte che deve proseguire senza pagina di parte, come le pagine finali di un libro le cui altre parti ne hanno una, prende \`page=false\`: il suo titolo, la sua palette e il suo stile valgono dalla pagina successiva.

## Un indice che si tiene aggiornato

:index{term="indice generale"}\`:::toc\` stampa l’indice: una voce per ogni titolo dei livelli indicati e una riga per ogni parte, con numeri, titoli, puntini di guida, numeri di pagina e, facoltativamente, una riga presa da un attributo del titolo. I numeri di pagina sono veri: il motore impagina il libro, legge dove è finito ogni titolo e ricompone l’indice finché i numeri non si assestano.

## Interruzioni e numerazione delle pagine

\`:::pagebreak\` comincia una nuova pagina, e può chiederne una dispari o una pari, aggiungendo una pagina bianca quando serve. \`:::numbering\` cambia la sequenza dei numeri di pagina a partire dalla pagina successiva, ed è così che le pagine preliminari numerate in cifre romane passano ai numeri arabi al primo capitolo. E dove un passo vuole un po’ più di aria sopra di sé, \`:::space\` lascia una riga vuota, o \`:::space{lines=2}\` due; le righe vuote in più nel Markdown non aggiungono nulla, come in qualsiasi Markdown.

# Un libro, molte lingue {#languages lead="Questa guida esiste in dodici edizioni, in sei scritture e due direzioni, e tutte condividono una sola grafica. Ogni edizione conserva solo ciò che la sua lingua ha bisogno di dire in modo diverso." summary="Edizioni, impostazioni generali e proprie, scritture e direzioni"}

Un libro tradotto di solito è un secondo libro. Il suo grafico apre il primo, ne salva una copia e comincia a cambiare le cose, e da quel momento ogni correzione alla grafica va fatta due volte, o dodici, a mano. Postext invece tiene insieme le edizioni di un libro: un solo progetto con una serie di capitoli per ogni lingua, una grafica condivisa e, per ogni lingua, un breve elenco delle impostazioni che fissa in modo diverso.

## Edizioni

:index{term="edizioni"}Un libro nella Sandbox può contenere più lingue. Ogni **edizione** ha i suoi capitoli, il suo nome e la sua descrizione e, dove una figura lo richiede, le sue illustrazioni; le risorse, i font e la grafica sono del libro. Il pannello Libri mostra un’etichetta per ogni lingua che un libro contiene.

Una nuova edizione nasce come copia di quella sullo schermo, ancora da tradurre, da **Aggiungi una lingua…** nel menu del libro. Quando la nuova lingua è l’arabo, il cinese o il giapponese, la copia prende strada facendo i valori predefiniti di quella lingua: il verso di lettura, la direzione di scrittura, i caratteri e le regole della sua tipografia.

## Impostazioni generali e proprie

La grafica di un libro in più lingue sta su due livelli. Le **impostazioni generali** sono quelle che ogni edizione usa:index{term="impostazioni generali"}; ogni lingua ha poi le sue **impostazioni proprie**, che nominano solo i campi che fissa in modo diverso e si fondono campo per campo con quelle generali. Un colore, un corpo o un margine cambiato nel livello generale raggiunge subito ogni edizione; cambiato nelle impostazioni proprie di una lingua, raggiunge solo quell’edizione.

Il pannello Grafica mostra i due livelli con un selettore in cima, tra _Tutte le lingue_ e la sola lingua corrente. Con il selettore su una lingua, un campo che quella lingua imposta da sé porta un segno. Un breve elenco in cima al pannello nomina ogni impostazione che la lingua fissa per sé.

:::callout{type="note" title="Come è composta questa guida"}
Le sette edizioni in scrittura latina condividono quasi tutto: delle impostazioni che fanno la grafica, ciascuna ne fissa per sé qualche decina, e sono tutte parole: i titoli dei suoi riquadri, i nomi dei suoi colori, stili e figure, il titolo nelle testatine e la lingua della sillabazione. Le edizioni greca e russa compongono la stessa grafica in caratteri che hanno i loro alfabeti. Le edizioni araba, cinese e giapponese tengono la stessa pagina, la stessa palette e le stesse parti, e impostano caratteri, direzione e verso di scrittura per le loro scritture.
:::

Questi numeri sono riportati nella :ref{id="edition-layers"}. La divisione non dipende da come è stata scritta la guida: è la più piccola serie di impostazioni proprie che ogni edizione possa avere, calcolata dal motore a partire dalle edizioni stesse. Ciò che resta fuori dall’elenco di un’edizione lo decide la grafica comune, e una correzione fatta lì si vede in tutte e dodici, senza doverla ripetere a mano.

## Che cosa cambia una lingua

La lingua del documento è un’impostazione, \`locale\`, e arriva più lontano della sillabazione. Sceglie i pattern di sillabazione, incorporati per ventuno lingue; i nomi dei tipi predefiniti di figura e tabella, _Figure_ in inglese, _Figura_ in spagnolo, _Abbildung_ in tedesco; l’ordine di un indice analitico; e le cifre, che un libro arabo può comporre in numeri indo-arabi. Un titolo o un paragrafo può cambiare lingua per conto suo, e poche parole in un’altra lingua si possono segnare in linea, così una citazione francese in un capitolo italiano va a capo secondo le regole francesi e con l’elenco francese delle parole da non dividere. Una lingua ha anche la sua convenzione di composizione, quando ne ha una, che un’edizione può prendere separatamente dai suoi caratteri.

Nessun carattere contiene ogni segno. Dove un carattere latino non ha le lettere matematiche, le frecce o il greco di una citazione, il **font dei simboli** del gruppo Tipografia li compone, a schermo, nel PDF e nell’EPUB, invece di una casella vuota. Il pannello Verifiche nomina ogni paragrafo i cui caratteri nessun font del libro sa disegnare.

## Sei scritture, due direzioni

Le edizioni di questa guida usano ogni tipo di composizione che il motore conosce. Le edizioni latine, quella greca e quella russa si compongono da sinistra a destra, giustificate e sillabate. L’edizione **araba** si legge da destra e si rilega a destra: le sue righe si giustificano allungando le lettere con la kashida dove la scrittura lo permette, non solo allargando gli spazi, numeri e parole latine conservano la loro direzione dentro la riga.

Le edizioni **cinese** e **giapponese** si compongono in verticale, in colonne che scorrono dall’alto in basso e si susseguono da destra a sinistra, rilegate a destra come quella araba. Le loro righe seguono le regole scritte di ciascuna lingua: quale punteggiatura può aprire o chiudere una riga, quanto spazio occupa una virgola, dove le parole latine si girano su un fianco e dove i numeri brevi stanno diritti nella colonna. Il giapponese aggiunge il **ruby**:index{term="ruby"}, piccole letture accanto ai caratteri difficili, scritte nel Markdown come \`:ruby[…]{rt="…"}\`.

## Tradurre con il motore sotto gli occhi

Poiché le pagine si compongono mentre scrivi, una traduzione si può giudicare mentre la si scrive. Una frase tedesca più lunga di un terzo della sua fonte inglese mostra subito il suo costo, in una colonna che sborda di una riga o in un titolo che non entra più nella sua fascia. Le edizioni di questa guida sono state composte ciascuna pagina per pagina con il pannello Verifiche aperto, leggendo le colonne in cerca di buchi e di chiusure corte, come farebbe un tipografo.

:::callout{type="try"}
Apri il pannello Libri e passa da una lingua all’altra di questa guida con i pulsanti della sua riga. Poi apri il pannello Grafica, porta il selettore in cima sulla sola lingua corrente e leggi l’elenco di ciò che questa edizione fissa per sé.
:::

:::part{number="III" title="Oltre il testo corrente" palette="band=#1f7a6d"}
9. Pagine composte
10. Fumetti e partiture
11. Esercizi e corsi
:::

# Pagine composte {#composed lead="Non ogni pagina è un fiume di testo. Una doppia pagina di un libro di testo, l’apertura di una rivista o un prontuario si costruiscono con cornici, ciascuna con il suo contenuto. Postext tiene le cornici in un modello e le parole nel Markdown." summary="Modelli di pagina, cornici, slot, doppie pagine e testo che non entra"}

I capitoli visti finora compongono il testo in colonne che scorrono di pagina in pagina, e il motore decide dove cade ogni riga. Una grande famiglia di libri funziona al contrario. In un libro scolastico ogni doppia pagina si disegna prima: una fascia per il titolo, un riquadro per la definizione, una striscia di fotografie, una colonna di esercizi, una carta geografica con le sue scritte. Le parole si scrivono per stare nelle cornici, e quando non ci stanno qualcuno le accorcia o sposta una cornice. Postext compone anche queste pagine, sotto il nome di **pagine composte**, e si attiene alla regola che segue il resto del motore: il Markdown dice che cos’è il contenuto, la configurazione dice dove va.

## Modelli e cornici

:index{term="pagine composte"}Un **modello di pagina** fa parte della configurazione:index{term="modelli di pagina"}, sotto \`pageTemplates\`. Nomina una serie di **cornici**: rettangoli collocati sulla pagina da un ancoraggio e uno scostamento o da una cella di una griglia, con una larghezza, un’altezza e uno stile di riquadro preso dagli stili dei riquadri del libro. Una cornice può essere alta quanto il suo contenuto, fissa, o arrivare fino al bordo della pagina; le cornici si possono impilare o mettere in fila come un **gruppo**, così quando una cresce le altre si spostano con lei. Un modello porta anche una **decorazione**: filetti, fasce, immagini e brevi testi collocati una volta sistemate le cornici, così una fascia può pendere da un riquadro e seguirlo.

In un modello non vivono parole. Una cornice ha un nome, una dimensione e un aspetto; il titolo che stampa, il testo che contiene e l’immagine che inquadra vengono tutti dalla pagina che la usa. È questo che permette alle dodici edizioni di questa guida di condividere un solo modello per il prontuario che chiude il libro, prima dell’indice analitico: ciascuna riempie le stesse cornici con le sue parole.

## Riempire le cornici dal Markdown

Una pagina composta è un blocco delimitato da quattro due punti che nomina il suo modello. Al suo interno, \`:::frame{slot="…"}\` manda il suo contenuto alla cornice con quel nome, e un titolo, una risorsa o un riquadro possono nominare uno slot proprio. Il contenuto che non nomina nulla va alla cornice segnata come cornice di **flusso** del modello, e il primo titolo va alla cornice che accoglie i titoli del suo livello. Il prontuario in fondo al libro è stato scritto così, e il suo Markdown si legge come quello di qualsiasi altro capitolo.

:::callout{type="note" title="Il blocco del prontuario"}
\`::::page{template="sheet"}\` lo apre e \`::::\` lo chiude. In mezzo, un titolo per l’intestazione, un paragrafo per la cornice di flusso, sei blocchi \`:::frame\` per le schede e uno per la legenda al piede della pagina. Posizioni, dimensioni e colori stanno nel modello, in Grafica › Pagina e colonne › Modelli di pagina.
:::

## Come si compone una pagina

Una pagina composta occupa una pagina tutta sua, o due per una doppia pagina, e il testo dopo il suo blocco comincia sulla successiva. Il motore colloca le cornici una dopo l’altra, riempie ciascuna con la tipografia del resto del libro, gli stessi stili di paragrafo, titoli, elenchi e chip, e disegna il suo riquadro alla dimensione finale. Le cornici si leggono nell’ordine in cui il loro contenuto compare nel Markdown, non in quello in cui vengono dipinte, così uno screen reader, il PDF taggato e l’EPUB a layout fluido leggono il titolo, poi il testo, poi i riquadri, come farebbe una persona.

## Quando le parole non entrano

Il testo scritto per una cornice non entra mai al primo tentativo. Un modello dice che cosa può fare la pagina, e il motore prova ogni passo in ordine e si ferma al primo che funziona. Una cornice che segue il suo contenuto cresce nello spazio che il suo gruppo le lascia; le cornici sotto di lei scendono; le cornici segnate per cedere si restringono; il testo si può comporre un po’ più stretto. Quando nulla di questo basta, il testo continua in un’altra cornice, concatenata come le cornici collegate di un programma di impaginazione, o in una pagina aggiunta dopo questa, sotto un segno che dice dove prosegue.

Ciò che la pagina non ha potuto sistemare viene segnalato nel pannello Verifiche con le sue proposte: quale cornice sborda, di quante righe e che cosa la farebbe entrare. Un **registro di ricomposizione** annota ogni mossa che il motore ha fatto per la pagina, così un grafico può vedere perché un riquadro è finito più in basso di dove lo metteva il modello. Nella Sandbox, un clic sull’avviso mostra la cornice, e i suoi campi sono a un clic di distanza.

## Doppie pagine e connettori

:index{term="doppie pagine"}Un modello può coprire due pagine affiancate come un solo foglio. Una **doppia pagina** si apre su un verso, aggiunge prima una pagina bianca quando il testo che la precede finisce su un verso, e lascia che cornici e decorazione attraversino il dorso dove il modello lo consente; un margine interno tiene tutto il resto lontano dalla piega. Cronologie, carte geografiche e aperture su due pagine si compongono così, e ogni pagina della doppia stampa comunque la sua testatina e il suo folio.

Le cornici si possono anche unire con **connettori**: linee, gomiti e curve tracciati tra due cornici che restano attaccati comunque le parole le spostino, per organigrammi, alberi genealogici e carte con le loro scritte. Le immagini in una cornice possono portare etichette ancorate a punti dell’immagine, con linee di richiamo e puntatori, così una carta dei fiumi tiene i nomi sui fiumi quando la carta viene ridimensionata o tradotta.

## I modelli nella Sandbox

I modelli si modificano nel pannello Grafica, dove ciascuno è disegnato con le sue cornici ed elencato con il numero di pagine che lo usano. Con l’anteprima in modalità **Grafica**, una pagina composta mostra la sua griglia e i suoi margini, un clic su una cornice la seleziona, un trascinamento la sposta e le sue maniglie la ridimensionano; il riquadro viene riscritto nel modello in millimetri. Quando altre pagine usano lo stesso modello, la Sandbox chiede se la modifica vale per tutte o solo per questa pagina, il che crea un nuovo modello basato sul primo.

Anche il percorso inverso esiste. Una pagina impaginata a mano si può salvare come modello, e un libro i cui vecchi stili contenevano le sue parole può spostarle nel Markdown, dove devono stare, con un solo comando per tutto il libro. Lì si correggono e si traducono come il resto del testo. Nel pannello Testo ogni pagina composta è un blocco \`::::page\`.

:::callout{type="try"}
Porta l’anteprima in modalità Grafica, vai al prontuario, subito prima dell’indice analitico, e trascina in basso una delle schede. La Sandbox chiede se cambiare il modello o solo questa pagina; scegli solo questa pagina e apri il pannello Testo per vedere il blocco che ora nomina un nuovo modello.
:::

# Fumetti e partiture {#comics lead="Alcuni libri parlano per immagini e altri per note. Un fumetto è un insieme di disegni e una sceneggiatura; una partitura è musica scritta come testo. In entrambi, Postext tiene le parole nel Markdown e si occupa da sé del lettering e dell’incisione." summary="Vignette, nuvolette, lettering, strisce e notazione musicale"}

Fumetti e musica sembrano l’opposto di ciò per cui esiste un motore di testo. Una tavola a fumetti si disegna, una partitura si incide, e nessuna delle due è una colonna di righe giustificate. Eppure entrambe, in fondo, sono fatte di testo. Ogni nuvoletta di un fumetto è una riga di dialogo da tradurre, letterare e far entrare in un disegno, e ogni battuta di una partitura è notazione che un musicista può scrivere in un editor di testo. Postext le tratta così: disegni e regole sono risorse e impostazioni, dialoghi e musica stanno nel capitolo.

## Immagini senza parole

:index{term="fumetti"}Un fumetto in Postext parte da disegni senza lettering. Ogni immagine può segnare ciò che non va mai ritagliato, la sua **zona sicura**, e dove stanno i personaggi: un punto per la bocca di chi parla, un riquadro per ogni volto, zone da cui le nuvolette devono restare lontane. Questi segni si fanno una volta sola, nel pannello Risorse, e ogni edizione del fumetto li usa.

La sceneggiatura è il Markdown del capitolo. Un blocco \`:::page\` divide una tavola in vignette con una breve formula, \`30 [30 | 20 | *] / *\` per una fila di tre vignette sopra una grande, dà a ogni vignetta la sua immagine ed elenca sotto ogni vignetta ciò che vi si dice, una riga per nuvoletta: \`maya: Nonno! Sono qui!\`. Una didascalia, un pensiero, un sussurro, un grido o un effetto sonoro sono la stessa riga con un’altra chiave o un altro stile.

## Lettering

:index{term="lettering"}Il motore lettera ogni nuvoletta allo stesso corpo, nel carattere di lettering del libro, come lavora un letterista. Divide le parole in righe che formano una sagoma arrotondata, corte in alto e in basso, poi disegna la nuvoletta intorno a esse con la stessa aria su ogni lato, la colloca nell’ordine di lettura dentro la vignetta, lontano dai volti e dalle zone che l’immagine segna, e punta la sua coda verso la bocca di chi parla. Il testo non si rimpicciolisce mai per entrare: una nuvoletta che non entra cambia forma, si sposta o viene segnalata nel pannello Verifiche, e allora si accorcia la battuta.

La striscia della :ref{id="guide-strip"} è stata letterata così. I suoi tre disegni non portano parole; il dialogo è fatto di tre righe di Markdown in questo capitolo, e ogni edizione di questa guida lo lettera nella sua lingua.

:::strip{split="* | * | *" span=page placement=top caption="Una striscia letterata dal motore. I disegni sono condivisi da tutte le edizioni di questa guida; le nuvolette sono scritte nel Markdown di ciascuna edizione." type=figure id=guide-strip}
::panel{art=strip-proof}
editor: L’edizione tedesca sborda di una riga a pagina 212.
::panel{art=strip-screen}
designer: Allora stringi il paragrafo, non la pagina.
::panel{art=strip-book}
sfx: FRUSC
:::

## Senso di lettura e traduzione

Un fumetto occidentale si legge da sinistra a destra, un manga e un fumetto arabo da destra a sinistra. Postext prende la direzione dalla lingua dell’edizione: un’edizione araba o giapponese dispone le vignette di ogni fila a partire da destra, rispecchia gli angoli e le inclinazioni e rilega il libro a destra, mentre le immagini restano come sono state disegnate. Le nuvolette giapponesi sono letterate in colonne verticali, con la punteggiatura girata per la colonna.

Una traduzione è lo stesso Markdown con altre parole. Le immagini, i ritagli e i segni sono condivisi; ogni edizione misura il proprio testo e colloca le proprie nuvolette. Lo spagnolo è circa un quinto più lungo dell’inglese e il cinese molto più corto, e le nuvolette cambiano dimensione di conseguenza, senza che nessuno le sposti a mano.

## Tavole, doppie pagine e strisce

Un fumetto può riempire una pagina, attraversare due pagine affiancate per un panorama, o stare nel testo come **striscia**, larga quanto una colonna o quanto la pagina, come la striscia quotidiana di un giornale. Una striscia si comporta come una figura: si può numerare e corredare di didascalia, citare con \`:ref\` e far flottare in testa o al piede di una pagina. Le ricette di giornale del [Ricettario](https://postext.dev/it/cookbook) compongono così le strisce, tra un articolo e l’altro.

## La musica come testo

:index{term="notazione musicale"}Una partitura si scrive nel capitolo come un blocco delimitato di notazione, come si scrive il codice in un libro tecnico. Postext legge quattro formati: **ABC**, compatto e facile da digitare, per melodie e canzoni; **MusicXML**, esportato dai programmi di notazione che usano i musicisti; **MEI**, per le edizioni critiche; e **Humdrum**, per corali e analisi. Il motore incide la musica con [Verovio](https://www.verovio.org), la libreria di incisione della Music Encoding Initiative, alla larghezza della colonna.

La melodia qui sotto è scritta in cinque righe di ABC nel Markdown di questo capitolo. Il motore la incide e la compone come una formula in display, sulla griglia della linea di base.

\`\`\`abc {alt="Una breve melodia in sol maggiore, in tre quarti"}
X:1
M:3/4
L:1/8
K:G
D2 | G2 B2 d2 | c2 A2 F2 | G4 B2 | A4 D2 | G2 B2 d2 | e2 c2 A2 | G6 |]
\`\`\`

Una partitura lunga si divide in **sistemi**, le righe di musica che un lettore segue, e i sistemi proseguono di colonna in colonna e di pagina in pagina come le righe di un paragrafo, senza mai tagliare un pentagramma. Un esempio musicale citato nel testo può invece essere una risorsa, numerata e con didascalia come una figura. L’aspetto della musica è un’impostazione: la dimensione dei pentagrammi, il font musicale, i numeri di battuta e i margini intorno a una partitura.

La musica è facoltativa: il motore di incisione pesa diversi megabyte e lo caricano solo i libri che contengono notazione. Le partiture si disegnano come vettori in ogni output e nel PDF accessibile sono taggate come figure.

# Esercizi e corsi {#exercises lead="Un libro di testo chiede a chi legge di fare qualcosa: scegliere, completare, abbinare, scrivere. Postext legge le domande e le loro risposte dal Markdown, stampa l’esercizio per l’alunno e lascia che le edizioni a schermo lo correggano." summary="Tipi di esercizio, chiavi delle risposte, soluzioni, edizioni a schermo e SCORM"}

Gli esercizi di un libro scolastico sono tra le pagine più noiose da comporre a mano. Ogni spazio da riempire deve essere abbastanza lungo per scriverci e non deve tradire la risposta con la sua lunghezza, le opzioni di una domanda si contrassegnano nello stile della collana, le soluzioni in fondo devono corrispondere alle domande all’inizio, e la guida per l’insegnante stampa le stesse pagine con le risposte già scritte. Tutto questo discende da due cose: che cos’è la domanda e qual è la sua risposta. Postext non chiede altro.

## Un esercizio nel Markdown

:index{term="esercizi"}Un esercizio è un blocco tra \`:::exercise\` e \`:::\`. I suoi primi paragrafi sono la consegna; ciò che segue è la domanda, scritta in un Markdown che un insegnante potrebbe battere senza manuale. Un elenco di attività con le opzioni giuste spuntate è una domanda a scelta multipla. Le parole tra doppie parentesi quadre sono spazi da riempire, e le parole all’interno sono le risposte. Coppie unite da una freccia sono un esercizio di abbinamento. Il motore ricava il tipo di esercizio da ciò che trova, e un attributo \`type\` lo dichiara quando il contenuto non basta.

I tre esercizi qui sotto riguardano questo libro. Sono stati scritti nel Markdown di questo capitolo in poche righe ciascuno, e il motore li ha numerati, ha contrassegnato le opzioni, ha disegnato gli spazi da riempire e ha composto i riquadri.

:::exercise{level=1}
Quale di queste cose decide la configurazione, e non il Markdown? Una sola risposta è giusta.

- [ ] Le parole di un titolo
- [x] Il colore della fascia del capitolo
- [ ] Quale figura cita un paragrafo
:::

:::exercise{bank level=2}
Completa le frasi con le parole del riquadro. Due parole restano fuori.

1. Una figura flotta in uno spazio libero dopo la sua [[citazione]].
2. Il motore divide un paragrafo in righe come un [[tutto]], non una riga alla volta.
3. Una pagina composta riempie un [[modello]] di cornici.

::bank[margine | colonna]
:::

:::exercise{level=2}
Abbina ogni output a ciò a cui serve.

- PDF/X -> La tipografia
- EPUB -> Un e-reader
- SCORM -> Un corso online
:::

## Dodici tipi

Postext conosce dodici tipi di esercizio, abbastanza per quasi tutto ciò che stampa un libro di testo: scelta multipla e vero o falso; testi da completare, con o senza banca di parole, e scelte inserite nella riga; abbinamenti, classificazioni in gruppi, riordino di elementi o delle parole di una frase; parole da evidenziare in un testo; domande aperte con righe o uno spazio rigato su cui scrivere; crucipuzzle e cruciverba, le cui griglie il motore costruisce dall’elenco delle parole; e operazioni in colonna, per l’aritmetica. Gli elementi si mescolano dove il tipo lo richiede, sempre allo stesso modo, così il PDF, lo schermo e le soluzioni concordano.

Un livello di difficoltà si stampa come pallini dopo il numero, icone di attività possono segnare gli esercizi da fare in coppia o a voce alta, e il primo elemento si può stampare già risolto come modello. Il loro aspetto è uno **stile di esercizio**: il bollino del numero, le etichette delle opzioni, l’aspetto di uno spazio da riempire, la rigatura di un’area di scrittura, il riquadro intorno all’esercizio, preso dagli stili dei riquadri del libro.

## Risposte e soluzioni

Ogni esercizio con punteggio ha una **chiave delle risposte** ricavata dalle sue risposte: l’opzione giusta, gli spazi in ordine, le coppie. Un blocco \`:::solution\` dentro un esercizio aggiunge una soluzione svolta in qualsiasi Markdown. Dove si stampano è un’impostazione dell’intero libro: da nessuna parte, subito dopo ogni esercizio, capovolte sotto di esso come nei libri di enigmistica, alla fine del capitolo, in un punto del capitolo che le richiede, o in un capitolo di soluzioni in fondo al libro. Questa guida tiene le sue risposte per lo schermo.

Una **guida per l’insegnante** è lo stesso libro con un’impostazione cambiata: ogni risposta stampata al suo posto, nel colore di una penna da correzione, spazi riempiti, opzioni cerchiate, linee di abbinamento tracciate. Basta cambiare quell’impostazione per stampare l’una o l’altra edizione.

## A schermo

Nella vista HTML e in un EPUB, agli esercizi si può rispondere. Nel PDF restano spazi da riempire a matita. Chi legge scrive negli spazi, spunta le opzioni e traccia le linee di abbinamento, poi verifica le risposte, chiede un suggerimento, guarda la soluzione o ricomincia. Le risposte giuste e sbagliate sono segnate con un colore e un simbolo e annunciate agli screen reader, e le risposte restano salvate nel browser, così chi legge le ritrova alla visita successiva.

:::callout{type="try"}
Apri la vista HTML su questo capitolo e rispondi ai tre esercizi. Verificali, poi passa alla vista PDF: gli stessi esercizi, composti per la matita dell’alunno.
:::

## Corsi

:index{term="SCORM"}Un libro con esercizi può diventare un corso. La vista **SCORM** della Sandbox raccoglie i capitoli e le sezioni che scegli in un pacchetto SCORM, il formato che leggono le piattaforme di apprendimento come [Moodle](https://moodle.org). Ogni parte del libro che la piattaforma segue riporta un punteggio, dagli esercizi risolti correttamente, se è completata, con ogni pagina vista e ogni esercizio verificato, e se è superata, rispetto a un voto fissato dal libro. Una verifica può limitare quante volte si controlla un esercizio, quante volte lo si ricomincia e quando compare la sua soluzione.

Il pacchetto porta il libro come lo mostra la vista HTML, impaginato dallo stesso motore, così il corso ha l’aspetto del libro stampato che gli alunni hanno sul banco.

:::part{number="IV" title="In pratica" palette="band=#c0452f"}
12. Scrivere per Postext
13. La Sandbox
14. Output: canvas, HTML, PDF ed EPUB
15. Dalle bozze alla stampa
16. Il libro in 3D
17. Strumenti intorno al motore
18. Roadmap e comunità
:::

# Scrivere per Postext {lead="Tutto questo libro è stato scritto in Markdown semplice, con una manciata di estensioni. Restano leggibili in qualsiasi editor di testo e dicono che cosa è il testo, mai dove va." summary="Markdown, direttive, riquadri e stili di paragrafo"}

I documenti Postext sono prima di tutto Markdown.:index{term="Markdown"} Chi conosce il Markdown può scrivere per Postext fin dal primo giorno; le estensioni compaiono solo dove un libro ha bisogno di qualcosa per cui il Markdown non ha mai avuto parole.

## Markdown semplice

Titoli da uno a sei cancelletti, paragrafi, citazioni in blocco, elenchi puntati, numerati e di attività (annidati di due spazi per livello, fino a cinque livelli) e formule fuori testo tra doppi segni di dollaro. Nel corpo del testo, i soliti grassetto e corsivo, più l’apice tra accenti circonflessi, come in 10^-8^, il pedice tra tilde, come in H~2~O, una riga attraverso le parole tra doppie tilde, come in ~~€ 165~~ € 129, la matematica in linea tra segni di dollaro e l’escape con la barra rovesciata per i caratteri letterali.

Conviene conoscere alcuni dettagli. Le righe consecutive di un paragrafo vengono unite, quindi gli a capo del sorgente non arrivano mai sulla pagina; un nuovo paragrafo richiede una riga vuota. Gli elenchi tollerano una sola riga vuota tra le voci, ma due righe vuote li chiudono. Gli elenchi numerati conservano il numero da cui partono, così un elenco può cominciare da 0 o da 5. E un titolo può forzare un a capo nel suo testo con due barre rovesciate, il che incide solo sui progetti grafici che stampano il titolo in grande (aperture e pagine di parte), mentre le testatine, l’indice e i segnalibri del PDF lo tengono su una sola riga.

Una parte del Markdown è lasciata fuori di proposito, perché un libro ha altri modi di dire le stesse cose: le immagini sono risorse anziché figure in linea, le tabelle sono risorse con un modello anziché tabelle disegnate con le barre verticali, e l’HTML grezzo non ha significato su una pagina stampata. I link sono attivi nella vista HTML e nel PDF, e il codice in linea tra apici inversi si compone nel carattere per il codice del libro, come la sintassi citata in queste pagine.

## Evidenziazioni, maiuscoletto e tabulazioni

Altri tre segni cambiano l’aspetto delle parole senza uscire dalla riga. \`:mark[…]\` stende una fascia di colore dietro un’espressione, :mark[come fa un libro di testo con ciò che conta], e le parole che copre vanno a capo, si sillabano e si giustificano come quelle intorno, così evidenziare un libro finito non sposta nessuna delle sue pagine. \`:smallcaps[…]\` compone le lettere minuscole in maiuscoletto, come per :smallcaps[Hamlet] nell’elenco dei personaggi di un dramma o per una sigla come :smallcaps[unesco], ricavato dalle maiuscole proprie del carattere e identico in ogni output. E \`:tab\` manda il resto di una riga a un arresto fissato dalla configurazione: un prezzo in fondo alla giustezza dopo una fila di puntini, o il punteggio di una domanda d’esame al margine.

Una porzione può anche prendere un aspetto con nome. \`:span[…]{style="…"}\` dà alle parole uno **stile di carattere**:index{term="stili di carattere"}, un carattere, un corpo, un peso, un colore, una spaziatura o il maiuscoletto presi da \`characterStyles\`, per il nome di un farmaco in un manuale di medicina o per chi parla in un copione. La fascia di un \`:mark\` viene da uno **stile di evidenziazione**: il suo colore e la sua opacità, un margine interno che può farla scendere tra le lettere come fa un evidenziatore, bordi che ondeggiano come un tratto fatto a mano, o una linea sotto o attraverso le parole, continua, doppia, a puntini, a trattini o ondulata; uno stile di carattere può nominarne uno. Una linea semplice non ha bisogno di stile: \`:underline[…]\` ne traccia una sotto le parole, :underline[come sotto queste], alla posizione e con lo spessore che dà il carattere. Word riceve ogni stile come stile di carattere, e l’EPUB a layout fluido come classe.

## Direttive e contenitori

Tutto il resto si esprime con un piccolo vocabolario di direttive, raccolte nella :ref{id="document-format"}. Le direttive di una riga cominciano con tre due punti e agiscono nel punto in cui compaiono. I contenitori racchiudono dei blocchi tra una riga di apertura con gli attributi e una riga di chiusura di tre due punti; si possono annidare, e uno rimasto aperto viene chiuso alla fine del capitolo, con un avviso.

I valori degli attributi si possono racchiudere tra virgolette doppie o semplici, o lasciare senza virgolette quando sono una sola parola, e una chiave da sola fa da flag. Una direttiva che il motore non conosce non viene scartata in silenzio: si stampa come un paragrafo, così nulla scompare, e il pannello **Verifiche** la segnala con il suo capitolo e la sua riga. Lo stesso accade con uno stile di riquadro o uno stile di paragrafo che la configurazione non definisce. Anche riquadri, note a piè di pagina e indice analitico si scrivono con direttive; hanno un capitolo tutto loro, il :ref{id="boxes"}.

## Richiamare le risorse

I rimandi meritano uno sguardo più attento, perché è con loro che si scrive la maggior parte dell’apparato di un libro. \`:ref{id="…"}\` stampa per impostazione predefinita l’etichetta breve e il numero (_Fig. 5.1_ nell’edizione italiana di questo libro) e incorpora la risorsa la prima volta che compare. Un attributo \`style\` stampa il solo numero o l’etichetta completa, _Figura 5.1_; \`case\` porta l’etichetta in minuscolo, in maiuscolo o con l’iniziale maiuscola, perché un rimando a inizio frase si legga correttamente; e \`text\` stampa qualsiasi formulazione, pur incorporando la risorsa e collegandola. Un rimando a un id che non esiste stampa un punto interrogativo e un avviso, così i rimandi rotti si scoprono prima che il libro vada in stampa.

\`::resource{id="…"}\` su una riga a sé inserisce una risorsa esattamente in quel punto, quando la sua collocazione dice _qui_; altrimenti vale semplicemente come menzione. Questo libro non lo usa da nessuna parte e lascia flottare ogni figura, che di solito è la scelta migliore, perché così il motore trova a ciascuna un posto vicino alla sua menzione.

## Rimandi e citazioni

:index{term="citazioni"}Lo stesso \`:ref\` richiama qualsiasi punto del libro:index{term="rimandi"} che porti un identificatore: un titolo scritto \`## Metodo {#method}\`, un riquadro aperto con \`{#id}\` o un’espressione marcata \`[queste parole]{#key}\`. Stampa _sezione 3.2_ o _capitolo 4_, il titolo con \`style=title\` o la pagina con \`style=page\`, e la pagina è quella giusta perché il motore impagina di nuovo il libro finché non si stabilizza. Ognuno di questi rimandi è un link nel PDF, nell’HTML e in queste anteprime.

Le opere si citano come fa Pandoc: tra parentesi quadre, \`[@garcia2020, p. 33]\`, o dentro la frase, \`@garcia2020\`, con i riferimenti nell’intestazione YAML o in un blocco \`:::references\` in BibTeX. Lo stile di citazione è un’impostazione, non una proprietà del testo: APA, Chicago, MLA, IEEE, Vancouver, ISO 690, GB/T 7714 o uno stile tuo, scelto in **Grafica › Citazioni**, dove un’anteprima mostra il risultato. La bibliografia segue l’ultimo capitolo, oppure si colloca dove è scritto \`:::bibliography\`. La citazione di un’opera assente dai riferimenti si stampa così come è scritta e compare tra gli avvisi.

## I link sulla carta

:index{term="link"}Un link al web si scrive come in qualsiasi Markdown, \`[parole](https://…)\`, e resta un link ovunque il lettore possa seguirlo: queste anteprime, l’HTML, il PDF e l’EPUB. Sulla carta si vedrebbero solo le sue parole. \`links.print\` decide che cosa aggiunge la pagina stampata: niente, l’indirizzo tra parentesi dopo le parole (\`'inline'\`), oppure una nota (\`'notes'\`) con l’indirizzo, un codice QR che il telefono apre, o entrambi. Le note dei link prendono la numerazione e lo stile delle note a piè di pagina. Questo libro stampa l’indirizzo abbreviato e il codice, come mostra la nota di questo link al [repository di Postext](https://github.com/drnachio/postext). Sullo schermo lo stesso link prende \`links.style\`, un colore e una linea sotto nelle uscite che scegli: qui il colore delle fasce dei capitoli, sottolineato, nella vista HTML, nell’EPUB e in SCORM.

## La matematica nel sorgente

La matematica si scrive in notazione LaTeX. Le formule in linea vanno tra singoli segni di dollaro, nel mezzo di una frase; le formule fuori testo vanno tra doppi segni di dollaro, su una riga a sé o come blocco di più righe. Un segno di dollaro che deve stamparsi come tale si fa precedere da una barra rovesciata. Una formula mai chiusa, o che MathJax non riesce a leggere, viene segnalata nel pannello **Verifiche** e sostituita sulla pagina da un segnaposto rosso, così non può finire inosservata nel PDF.

## Codice

Un brano di codice più lungo è un **listato**, scritto tra due righe di tre apici inversi. Tutto ciò che sta in mezzo resta com’è scritto, spazi e righe vuote compresi, e nulla viene letto come Markdown. La parola dopo gli apici di apertura indica il linguaggio, e il motore colora parole chiave, stringhe, numeri e commenti di una dozzina di linguaggi; gli attributi aggiungono un titolo, i numeri di riga e una tinta dietro le righe che contano:

\`\`\`js {title="chapter.js" lineNumbers highlight="4"}
import { buildDocument } from 'postext';
import { renderToPdf } from 'postext-pdf';

const doc = buildDocument(markdown, config);
const pdf = await renderToPdf(doc, { fontProvider });
\`\`\`

Una riga più larga della sua colonna va a capo sotto un piccolo segno, oppure l’intero listato si compone un po’ più piccolo, oppure la riga si taglia sul bordo, come stabilisce lo stile del codice, in Grafica › Tipografia › Codice. Un listato lungo si divide tra le righe come un riquadro, senza mai lasciarne meno di due da una parte o dall’altra, e può anche estendersi su tutta la pagina o flottare in testa o al piede di una colonna.

## Stili di paragrafo

\`:::paragraphs{style="…"}\` applica uno stile di paragrafo con nome ai paragrafi che racchiude: un’epigrafe, una dedica, una bibliografia, un colophon. Uno stile può cambiare il carattere, il corpo, l’interlinea, il colore, l’allineamento (compresi il centrato e l’allineamento a destra), il rientro e la spaziatura. La firma che chiude l’ultimo capitolo di questo libro è uno di questi. Uno stile può anche aprire il suo primo paragrafo con un **capolettera**, un’iniziale alta due o tre righe, e l’attributo \`dropcap\` di un titolo lo attiva o lo disattiva per il paragrafo che segue, senza toccare lo stile né gli altri titoli.

## Scrivere bene per il motore

Alcune abitudini rendono più facile il lavoro del motore e migliori le pagine. Introduci ogni elenco con una frase, così l’elenco non è mai la prima cosa sotto un titolo; il pannello **Verifiche** può segnalare quelli che lo sono. Tieni i titoli in ordine, senza saltare livelli. Cita ogni figura e ogni tabella nel testo, vicino a dove la vuoi: la menzione decide dove può andare la risorsa e quale numero riceve. Lascia la collocazione alla configurazione, a meno che una risorsa non abbia davvero bisogno di una posizione tutta sua. Segna le voci dell’indice analitico dove il testo ne tratta, non ovunque vengano nominate. E scrivi un testo alternativo per ogni figura, perché il PDF accessibile lo offre a chi non può vedere l’immagine.

## L’intestazione YAML

I metadati di un libro stanno nell’intestazione YAML (il front matter) in testa al primo capitolo: titolo, sottotitolo, autore e data di pubblicazione, a disposizione di ogni slot grafico come segnaposto. La copertina di questo libro prende da lì il titolo e il sottotitolo. Qualsiasi altra chiave viene conservata per l’applicazione ospite; l’intestazione YAML dei capitoli successivi viene ignorata, con un avviso, tranne una riga \`chapterStyle:\`.

# La Sandbox {lead="La Sandbox è il motore con un editor intorno: la pagina che stai leggendo, il Markdown da cui viene e ogni impostazione che le ha dato forma, fianco a fianco e in diretta." summary="L’editor, i pannelli, i progetti, i preset e la condivisione"}

Tutto ciò che questo libro descrive si può provare subito, senza scrivere codice. La Sandbox non è una demo costruita sopra Postext; è il motore stesso, in un’interfaccia pensata per due pubblici insieme: chi sviluppa e sta valutando la libreria, e chi progetta e vuole vedere che cosa fa ogni opzione.

## Visita guidata dell’interfaccia

:index{term="Sandbox"}L’interfaccia segue la disposizione di un editor familiare, abbozzata nella :ref{id="sandbox-ui"}. Una **barra delle attività** a sinistra passa da un pannello all’altro tra otto: Libri, Capitoli, Testo, Risorse, Font, Grafica, Copertina e Verifiche, quest’ultimo con il numero dei problemi aperti. Una **barra laterale** ridimensionabile ospita il pannello attivo; un clic sull’icona attiva la richiude. L’**area di visualizzazione**, a destra, mostra la stessa impaginazione in sei schede: Canvas, PDF, Folio, HTML, EPUB 3 e SCORM. L’interfaccia parla inglese, spagnolo, catalano, francese, tedesco, italiano, greco, russo, portoghese del Brasile, cinese semplificato, giapponese e arabo, e in arabo va da destra a sinistra; un’impostazione per pulsanti e campi grandi rende ogni comando più facile da raggiungere al tocco o con una mano poco ferma.

La barra laterale e l’area di visualizzazione si dividono la finestra, e il confine tra le due si può trascinare. Ogni pannello e l’area di visualizzazione ricordano il proprio stato da una visita all’altra: lo zoom e la modalità di visualizzazione del canvas, la modalità a colonne della vista HTML, i gruppi aperti nel pannello **Grafica**. Il tema e la lingua dell’interfaccia si cambiano dal piede della barra delle attività, e la lingua dell’interfaccia è indipendente da quella del libro.

## Modificare un libro

L’editor del pannello **Testo** evidenzia il front matter e la matematica, e la sua barra degli strumenti inserisce formattazione, elenchi, interruzioni di pagina e cambi di numerazione. In cima, un **selettore dei capitoli** passa da un capitolo all’altro del libro e ne mostra gli intervalli di pagine; ogni capitolo conserva la propria cronologia degli annullamenti e il proprio cursore. Editor e pagine restano allineati nei due sensi: un clic su una parola della pagina porta il cursore su quella parola nel Markdown, e selezionare del testo lo evidenzia sulla pagina. Il pannello **Capitoli** mostra il libro aperto nel suo insieme, con i capitoli in ordine e i loro intervalli di pagine.

**Trova e sostituisci**, nell’intestazione del pannello Testo o con :chip[⌘ F], cerca nel capitolo a schermo o in tutto il libro, segni compresi, con interruttori per maiuscole, parole intere, accenti ed espressioni regolari. Una sostituzione su più capitoli chiede prima conferma, ed è un solo passo della cronologia, così un solo annullamento la riporta indietro.

La barra sopra l’anteprima passa tra due modi di lavorare. In modalità **Contenuto** si modifica il testo, nel pannello Testo e sulle pagine; in modalità **Grafica** si modificano gli stili e i modelli di pagina, e un clic sulla pagina sceglie lo stile o la cornice che ha disegnato ciò che sta sotto il puntatore. Un secondo clic nello stesso punto sale di un livello, dalla parola al suo paragrafo, al suo riquadro e alla sua pagina, e :chip[⌘ Z] annulla l’ultima modifica dell’uno o dell’altro tipo, una parola scritta o un’impostazione cambiata, da un’unica cronologia.

L’editor tiene d’occhio anche il libro. Il suo menu dei capitoli elenca ogni capitolo con le pagine che occupa, non appena sono note, e passare a un altro capitolo sposta su di esso le anteprime. I capitoli si possono creare, rinominare, riordinare, dividere ai titoli di primo livello o unire al precedente, e il capitolo intero si può esportare come file Markdown o sostituire con uno. Un libro di centoventi capitoli funziona come uno breve: il menu li elenca sotto le loro parti e, oltre i trenta, si apre con un campo di ricerca che trova un capitolo dal numero o da una parola del titolo.

## Configurazione

Il pannello **Grafica** modifica l’intera configurazione (più di cinquecento campi) per gruppi: pagina e colonne, sistema di scrittura, colori, tipografia, composizione, titoli e indice, elenchi, figure e tabelle, riquadri, esercizi, fumetti, intestazioni e piè di pagina, parti, esportazione, Folio (il libro in 3D), copertina e impostazioni avanzate. Una casella di ricerca trova qualsiasi opzione per nome, e il filtro **Modificate** mostra ciò che differisce dai valori predefiniti. Ogni campo e ogni sezione si possono reimpostare singolarmente, e la configurazione si può esportare e importare come file. In un libro con più lingue, un selettore in cima al pannello sceglie tra le impostazioni che tutte le edizioni condividono e quelle dell’edizione sullo schermo, come spiega il :ref{id="languages"}.

## Le sei viste

La vista **canvas** è l’anteprima di lavoro: ingrandisce da un quarto delle dimensioni reali fino a quattro volte, adatta la pagina alla larghezza o all’altezza dell’area di visualizzazione e mostra pagine singole o doppie pagine, con la prima pagina da sola come recto, come si apre un libro stampato. La vista **PDF** genera un vero PDF nel browser e lo mostra nel visualizzatore del browser stesso, con i pulsanti per rigenerarlo, scaricarlo e stamparlo. La vista **Folio** mostra il libro rilegato e aperto su una scrivania, in tre dimensioni, con fogli che girano sotto la mano; ha un capitolo tutto suo, _Il libro in 3D_. La vista **HTML** mostra la stessa impaginazione come HTML posizionato, isolato dal resto della pagina, con un comando per la dimensione del testo e due modalità di lettura: una sola colonna che scorre, o tante colonne quante ne entrano nello schermo. La vista **EPUB 3** scrive il libro come e-book, nel browser, in uno di due layout: un **layout fisso** conserva le pagine stampate riga per riga, con testo vero che si può selezionare e cercare; un libro **a layout fluido** lascia che il testo si adatti allo schermo e alla dimensione dei caratteri scelti da chi legge. Un piccolo lettore dentro la scheda mostra il file che stai per scaricare: i tasti freccia, uno scorrimento sul telefono o i pulsanti ne girano le pagine, e un elenco porta a qualsiasi capitolo. La vista **SCORM** raccoglie i capitoli e le sezioni che selezioni in un albero del libro in un corso per una piattaforma di apprendimento come Moodle, a pagine fisse o a layout fluido; i suoi esercizi inviano i punteggi alla piattaforma. La piattaforma sa anche se ogni parte è completata, con ogni pagina vista.

Le viste canvas, HTML e Folio possono impaginare il capitolo corrente o l’intero libro; il PDF ha una scelta propria, così un singolo capitolo si può controllare in bozza rapidamente mentre le anteprime mostrano il libro; l’EPUB e il pacchetto SCORM si impaginano sempre a partire dal libro intero. Un libro composto in verticale, come l’edizione cinese di questa guida, si legge nella vista HTML solo pagina per pagina, perché un’unica colonna a scorrimento ne coricherebbe le righe su un fianco. Nella vista Folio lo stesso libro si presenta specchiato, con il dorso a destra, e i suoi fogli e i tasti freccia girano nell’altro senso, come in un volume cinese.

## Sul telefono

Sotto la larghezza di un tablet la Sandbox si riorganizza. La barra dei pannelli si sposta al piede dello schermo, un pannello aperto copre l’anteprima invece di affiancarla, e chiudendo il pannello si ritrova l’anteprima alla pagina che mostrava. Le barre degli strumenti delle anteprime si agganciano lungo il bordo inferiore, dove arriva il pollice, e vanno a capo su una seconda riga quando lo schermo è stretto. Un telefono non può mostrare un PDF dentro una pagina, quindi la vista PDF propone invece di aprire il file; e poiché un telefono concede a una scheda del browser meno memoria di quanta ne serva a un libro in tre dimensioni, lì la vista Folio non c’è.

## Risorse e font

Il pannello **Risorse** elenca le risorse del libro per tipo. Le immagini e i file SVG si possono trascinare dentro, le tabelle si modificano in un editor simile a un foglio di calcolo, con celle unite, riempimenti, immagini, larghezze di colonna e incolla da un foglio di calcolo, e il testo di un diagramma SVG si può modificare sul posto. Un clic su una didascalia, una nota, una cella o il testo di un diagramma nell’anteprima lo apre nel pannello. Il pannello **Font** aggiunge famiglie tue, peso per peso, nei consueti formati per il web e per il desktop.

Ogni risorsa ha una vista di dettaglio con il suo id, il tipo, la didascalia, la nota e il testo alternativo, la collocazione (posizione, estensione, rotazione, larghezza, allineamento e una didascalia a lato) e un’anteprima dal vivo. Il pannello **Font**, dal canto suo, verifica che ogni famiglia nominata dalla configurazione abbia i pesi e gli stili che le servono, e avvisa delle varianti mancanti o duplicate.

Nel canvas una figura si può anche spostare a mano, in un’altra colonna o in un altro spazio fino a tre pagine dopo il suo richiamo. Quel **fissaggio** si prova per primo e si abbandona, con una nota nel pannello Verifiche, quando lo spazio non va più bene. Appartiene a una sola impaginazione, e una correzione o una traduzione può lasciarlo a indicare una pagina che non ha più senso, così è l’ultimo passo di un libro, non il primo; le regole della :ref{id="float-slots"} sono ciò su cui un libro deve contare. Due impostazioni del gruppo Figure e tabelle aiutano senza fissare nulla: \`footFloatRow\` mette una accanto all’altra, una per colonna, le figure che si incontrano al piede di una pagina, e \`alignFloatsAcrossColumns\` allinea le figure che condividono una fascia della pagina. Entrambe valgono per tutto il libro, e una correzione al testo non le rende mai vecchie.

## Avvisi

Il pannello **Verifiche** elenca tutto ciò che il motore ha notato mentre componeva il libro: font che non si sono caricati, righe troppo spaziate, livelli di titolo saltati, contenitori non chiusi, direttive e stili sconosciuti, risorse mancanti e riquadri troppo alti per la loro colonna. Ogni avviso indica il suo capitolo e la sua riga, e un clic ti porta lì.

## Progetti, preset e condivisione

Il tuo lavoro si salva nel browser mentre scrivi. I **progetti** sono libri conservati in locale, elencati sotto **I miei libri** nel pannello **Libri**, ognuno con nome, descrizione e immagine di copertina; si possono duplicare, esportare e importare. I **preset** sono libri in sola lettura da cui partire, elencati sotto **Libri di esempio**: questa guida e una galleria di edizioni dimostrative (una rivista di astronomia, un _Don Chisciotte_ illustrato, un catalogo di mostra, due manuali universitari, _Il sogno della camera rossa_ in cinese, _Le mille e una notte_ in arabo, rilegate a destra, e un _Paradiso perduto_ annotato con le tavole di Doré), ciascuna composta con un progetto grafico tutto suo. **Crea una mia copia** trasforma uno di questi in un tuo progetto. Il menu della riga di un libro lo scrive anche intero come PDF, come pagina HTML o come EPUB 3, aperto o no: viene impaginato a parte rispetto al libro a schermo, nella lingua che scegli, e il libro su cui stai lavorando resta com’era. Il menu **Nuovo** apre come nuovo libro un file .postext o un documento InDesign.

Un libro viaggia come un unico file **.postext**: i suoi capitoli, la configurazione, le risorse e i font, più l’impaginazione già calcolata, così si apre già impaginato. Le ricette del [Ricettario](https://postext.dev/it/cookbook) si aprono nella Sandbox allo stesso modo, come libri tuoi; una ricetta che hai già aperto ti chiede se aprire la tua copia, con le tue modifiche, o sostituirla con la versione pubblicata, che nel frattempo potrebbe essere stata corretta.

I preset seguono la loro fonte. Quando il pacchetto di un preset cambia sul server, la Sandbox se ne accorge in pochi secondi: un preset mai toccato si ricarica da solo, e uno che hai modificato mostra un banner che propone di ricaricarlo, così il lavoro in corso non viene mai sovrascritto. I preset si possono nascondere dall’elenco e mostrare di nuovo, e ognuno si può aprire in una qualsiasi delle sue lingue quando ne ha più d’una, come questa guida, che esiste in inglese, spagnolo, catalano, francese, tedesco, italiano, greco, russo, portoghese del Brasile, cinese semplificato, arabo e giapponese. E la barra degli indirizzi contiene sempre un permalink a ciò che stai guardando: il libro, la lingua, il visualizzatore, il capitolo e la pagina.

:::callout{type="try"}
Scorri fino a una pagina che ti piace e copia l’indirizzo dal browser: aprendo quel link vedrai lo stesso libro, nello stesso visualizzatore, alla stessa pagina.
:::

## Incorporare la Sandbox

La Sandbox è essa stessa un pacchetto, _postext-sandbox_, un componente React che qualsiasi applicazione web può incorporare. L’applicazione ospite decide il Markdown e la configurazione iniziali, la lingua dell’interfaccia e ogni etichetta, le fonti dei preset che offre, e il selettore del tema, il selettore della lingua e il link alla home che mostra. La Sandbox che stai usando è esattamente quel componente, incorporato nel sito di Postext: ciò che vedi qui puoi offrirlo tale e quale in un sito tuo.

Il componente pubblica inoltre nella pagina i suoi strumenti per gli agenti: un assistente che lavora nel browser può aprire un libro, modificarne il testo, cambiare la configurazione e leggerne gli avvisi con gli stessi comandi di chi scrive. Ogni strumento risponde con ciò che mostra l’interfaccia: le pagine a cui arriva ogni capitolo e gli avvisi del pannello **Verifiche**. Il capitolo sugli strumenti racconta come se ne serve un agente.

# Output: canvas, HTML, PDF ed EPUB {#output lead="Un albero, quattro output. Il canvas fa da anteprima, l’HTML si legge a schermo, il PDF va in stampa e l’EPUB arriva sul dispositivo di chi legge, e tutti si scrivono a partire dalla stessa impaginazione." summary="I renderer, il PDF accessibile, i libri EPUB e l’uso della libreria"}

Poiché ogni renderer legge lo stesso VDT, la promessa _ciò che vedi è ciò che ottieni_ va presa alla lettera: gli a capo, i confini di pagina e la posizione di ogni figura coincidono tra canvas, HTML e PDF, e un EPUB a layout fisso li conserva anch’esso. Un EPUB a layout fluido rinuncia di proposito alla pagina e conserva tutto il resto che l’impaginazione ha risolto: i numeri, le note, i rimandi e i numeri delle pagine stampate. La skill per agenti che porta in Postext libri già esistenti verifica il proprio lavoro con questi output, come mostra il :ref{id="skill-tutorial"}.

## Canvas

Il renderer canvas disegna una pagina su un canvas HTML, a qualsiasi risoluzione. Nella Sandbox è l’anteprima dal vivo, con zoom e pagine singole o doppie.

## HTML

Il renderer HTML restituisce HTML posizionato in modo assoluto, con CSS editoriale: ogni riga dove l’ha messa l’impaginazione, nel suo font esatto, nel suo corpo e sulla sua linea di base. Nella Sandbox, la scheda HTML isola l’output in uno Shadow DOM e aggiunge una modalità di lettura con una sola colonna a scorrimento o tante colonne quante ne entrano nello schermo. Un insieme di modifiche valide solo a schermo può adattare il progetto grafico alla lettura su schermo senza toccare le pagine di stampa.

Il renderer accetta una funzione che trasforma l’id di file di una risorsa in un URL, così le immagini si possono servire da qualsiasi luogo, e un colore di sfondo per la pagina. Il suo output è semplice markup con CSS, senza script, pronto per un hosting statico una volta calcolata l’impaginazione in un browser. \`renderHtmlBook\` va oltre e scrive un libro intero come una sola pagina: le pagine di ogni capitolo, il testo selezionabile e ricercabile, rimandi che collegano i capitoli ed esercizi a cui si può rispondere. Lo scrivono sia il comando \`html\` della riga di comando sia lo scaricamento di un libro come HTML nella Sandbox.

## PDF

:index{term="PDF"}Il pacchetto _postext-pdf_ trasforma il VDT in un vero PDF, per un documento o per un libro intero. Non misura mai di nuovo: le metriche del canvas sono la fonte di verità e il PDF si limita a trasportarle, ed è per questo che le righe vanno a capo esattamente negli stessi punti. Alle pagine aggiunge i segnalibri ricavati dai titoli e dalle parti, etichette di pagina che corrispondono ai numeri stampati, rimandi cliccabili e figure SVG vettoriali.

I font arrivano al PDF tramite un **fornitore di font**, una funzione che restituisce i byte di una famiglia in un dato peso e stile; nella Sandbox scarica i font statici da Fontsource, e i font personalizzati vengono dal pannello Font. I byte delle risorse si consegnano allo stesso modo, per id di file, e il rendering riferisce i suoi progressi e gira in un worker tutto suo quando glielo si chiede.

## Accessibile per impostazione predefinita

:index{term="PDF!accessibile (PDF/UA)"}Ogni PDF è **taggato** per impostazione predefinita, secondo lo standard PDF/UA-1: un albero di struttura di titoli, paragrafi, elenchi, tabelle e figure in ordine di lettura, un testo alternativo per ogni figura, la lingua del documento, e gli elementi decorativi marcati come artefatti perché gli screen reader li saltino.

Il tagging segue l’impaginazione anziché il sorgente. I paragrafi divisi tra colonne e pagine sono taggati come un unico paragrafo, gli elenchi tengono insieme le loro voci, le tabelle conservano le celle di intestazione, e le figure portano il loro testo alternativo.

## Moduli nel PDF

Un chip con un attributo \`field\` diventa un campo del PDF che chi legge compila:index{term="PDF!campi modulo"}: una casella per un testo o un numero, una casella di spunta o una scelta tra opzioni, disegnata nello stile del chip. \`:chip[ ]{style="field" field="total" format="currency" calc="sum(a, b)"}\` è un campo che somma altri due e scrive il risultato come importo. Un calcolo somma, moltiplica, fa la media o prende il minimo o il massimo di altri campi, così un modulo d’ordine si totalizza da solo in Acrobat, in Firefox e nella maggior parte dei visualizzatori. Un file PDF/X, che non ammette campi interattivi, stampa i valori come testo.

## Il colore per la stampa

Il PDF disegna i colori della configurazione come sono scritti, e può forzarli in CMYK per la stampa offset o in scala di grigi per i lavori a un solo colore. Un libro preparato per la stampa va oltre, con un profilo ICC, il PDF/X, un nero che si stampa con un solo inchiostro e un preflight di ogni pagina, l’argomento del :ref{id="press"}.

## Libri interi

Il PDF di un libro non è una concatenazione di file separati. Il renderer riceve l’impaginazione di ogni capitolo e scrive un unico documento: le etichette di pagina proseguono da un capitolo all’altro, i segnalibri formano un solo albero con le parti sopra i loro capitoli, e la struttura accessibile dell’intero libro è un unico albero in ordine di lettura. Poiché ogni capitolo è stato impaginato come continuazione dei precedenti, le pagine del capitolo sette nel PDF del libro sono esattamente le pagine del capitolo sette stampato da solo.

## I font nel PDF

Postext incorpora ogni carattere usato dall’impaginazione, un file statico per peso e per stile. I font TrueType vengono ridotti ai glifi che il libro usa, il che mantiene i file leggeri anche con quattro famiglie, e i font OpenType con contorni PostScript si incorporano interi, perché alcuni visualizzatori non sanno leggerne i sottoinsiemi. Ogni font incorporato riconduce i suoi glifi ai caratteri, legature comprese, così una frase copiata dal PDF si legge com’era scritta e una ricerca trova ogni parola. Una famiglia disponibile solo in WOFF non si può incorporare in modo affidabile; i file WOFF2, TrueType e OpenType funzionano tutti.

## EPUB 3

:index{term="EPUB"}Il pacchetto _postext-epub_ scrive un libro impaginato come file EPUB 3, il formato delle librerie digitali, delle biblioteche e delle app di lettura. Legge gli stessi documenti di capitolo del PDF di un libro intero, così numeri di pagina, note, citazioni, rimandi, sommario e indice analitico arrivano già risolti. EPUB definisce due versioni, messe a confronto nella :ref{id="epub-renditions"}, e il generatore produce l’una o l’altra a partire dalla stessa impaginazione.

Un **layout fisso** conserva la pagina stampata. Ogni pagina diventa un documento a sé, delle dimensioni della pagina, con il testo dove lo mette il PDF e nei font del libro, così colonne, elementi flottanti, testatine, aperture e ogni a capo sopravvivono. Il testo resta testo: si può selezionare, cercare e far leggere ad alta voce, e i link del libro funzionano da una pagina all’altra. Le doppie pagine si accoppiano come in stampa, e un libro rilegato a destra, in arabo o in cinese verticale, si sfoglia da destra a sinistra. È adatto ai libri le cui pagine sono progettate come pagine, letti su uno schermo grande.

## Libri a layout fluido

Un libro **a layout fluido** rinuncia alla pagina e conserva il testo. Ogni capitolo diventa un unico documento che il sistema di lettura ricompone per il proprio schermo, nel carattere, nel corpo e con i margini scelti da chi legge. Il generatore non torna al Markdown: ricostruisce ogni paragrafo dalle righe composte dal motore, togliendo i trattini aggiunti dagli a capo e tenendo quelli che appartengono alla parola, così un paragrafo diviso tra due colonne o tra due pagine torna a essere un solo paragrafo. Figure e tabelle seguono il testo che le cita, con le loro didascalie numerate e il testo alternativo; le tabelle restano tabelle vere, con righe di intestazione e celle unite; i riquadri diventano aside con i loro titoli; e le note rimandano alla fine del capitolo, con un link per tornare indietro. Ogni pagina stampata lascia un marcatore dove comincia il suo testo, così chi legge può trovare la pagina 112 dell’edizione stampata, e l’indice analitico punta a quei marcatori.

L’aspetto viene dalla configurazione. Un foglio di stile che ne deriva dà ai titoli, ai riquadri, alle tabelle, alle didascalie e agli elenchi i loro corpi e i loro colori, in proporzione al testo corrente, così la dimensione scelta da chi legge si riflette su tutto. I paragrafi composti in uno stile di paragrafo lo conservano, perché l’impaginazione registra quale stile ha composto ciascun blocco, le didascalie di ogni tipo conservano il proprio stile di didascalia, le parole sottolineate si compongono in \`<u>\`, e i livelli dell’indice analitico si distinguono allo stesso modo; un capitolo configurato diversamente, o una parte che ricolora il libro, aggiunge un secondo foglio con le sole regole che cambiano.

Entrambe le versioni hanno la stessa navigazione: un sommario ricavato dai titoli e dalle parti, un elenco dei numeri delle pagine stampate e punti di riferimento per la copertina, il sommario stampato e l’inizio del testo. Ogni famiglia nominata dal progetto grafico viene incorporata, a meno che non sia contrassegnata come non ridistribuibile. Entrambe portano i metadati di EPUB Accessibility 1.1, ed entrambe superano W3C EPUBCheck, il validatore che le librerie digitali applicano ai file che ricevono, senza errori né avvisi, per questa guida e per ogni libro di esempio. Il generatore legge gli stessi capitoli impaginati che riceve \`renderToPdf\`, perciò numeri di pagina, note, rimandi e indice analitico arrivano nel file già risolti; l’opzione \`layout\` sceglie tra le due versioni. La stessa libreria rilegge un file EPUB con \`readEpub\`, senza \`DOMParser\`, ed è su questa funzione che si basa il lettore della Sandbox. Nella Sandbox, la scheda **EPUB 3** scrive il file in un worker ed elenca tra i suoi avvisi ciò che non può portare.

## Usare la libreria

Il motore è distribuito su npm come [_postext_](https://www.npmjs.com/package/postext), per l’impaginazione e i renderer canvas e HTML, con un pacchetto per ciascun output più pesante: _postext-pdf_ per il PDF, _postext-epub_ per l’EPUB 3 e _postext-folio_ per il libro in 3D. Sono tutti moduli ES con licenza MIT.

Il motore di impaginazione gira nel browser, dove misura con i font che vede chi legge, e anche in Node, Bun o Deno, se gli si dà un canvas su cui misurare, come \`@napi-rs/canvas\`; _postext-pdf_ e _postext-epub_ girano in entrambi, così impaginazione, PDF ed EPUB si possono produrre tutti su un server. Un libro intero viaggia allo stesso modo: \`openBundle\` legge un file .postext, \`buildBundle\` ne impagina i capitoli in ordine, e il risultato va dritto a \`renderToPdf\` o a \`renderToEpub\`. La documentazione percorre l’intero cammino, dall’installazione dei pacchetti a un primo PDF, e nessun passo richiede la Sandbox.

:::callout{type="note" title="Quattro passaggi"}
1. Carica i font nominati dalla configurazione, così il browser può misurarli
2. Costruisci il documento con \`buildDocument(content, config)\`
3. Disegna le sue pagine con \`renderPage\`, oppure trasformale in HTML con \`renderToHtml\`
4. Per la stampa, passa lo stesso documento a \`renderToPdf\` con un fornitore di font; per gli e-book, passa i capitoli a \`renderToEpub\`
:::

## Pagine come immagini, da uno script

Una pagina non ha bisogno di un browser per diventare un’immagine. In Node il renderer canvas disegna su un canvas precompilato e codifica la pagina in JPEG o PNG. È così che la skill per agenti che porta i libri in Postext guarda il proprio lavoro: dopo ogni modifica disegna solo le pagine su cui sta lavorando, in un secondo o due, e costruisce il PDF alla fine, per le verifiche a cui solo un PDF sa rispondere.

Il :ref{id="skill-tutorial"} mostra la skill dall’inizio alla fine: riceve il PDF di riferimento, i font e le illustrazioni originali, propone una scheda tecnica, compone il primo capitolo e verifica ogni pagina che compone.

# Dalle bozze alla stampa {#press lead="Un tipografo fa domande diverse da quelle di chi legge. Ogni immagine è abbastanza nitida alla sua dimensione di stampa, il nero del testo usa un solo inchiostro, le illustrazioni vanno oltre il taglio? Postext risponde prima che il file lasci il browser." summary="Verifiche, contrasto, colore ICC, PDF/X, nero e preflight"}

Un libro si finisce due volte. È finito per chi legge quando il testo è giusto e le pagine hanno l’aspetto che devono avere; è finito per la stampa quando il file rispetta le regole della macchina che lo stamperà. Postext tiene le due liste nello stesso posto, così un problema si vede quando c’è ancora tempo per correggerlo nel Markdown o nella configurazione. La prima lista è nel pannello Verifiche, e il preflight per la tipografia vi aggiunge la seconda, prima che il PDF sia esportato.

## Il pannello Verifiche

:index{term="pannello Verifiche"}Tutto ciò che il motore nota si raccoglie nel pannello **Verifiche**, nell’ordine in cui lo affronterebbe un redattore di produzione: prima i font, poi figure e tabelle, testo e marcatura, grafica, contrasto, composizione, preflight e browser. Ogni voce indica il suo capitolo e la sua riga, e un clic porta lì. Quali verifiche girano è un’impostazione, in Grafica › Avanzate › Avvisi, così un libro può zittire un avviso che accetta di proposito.

Alcune verifiche riguardano il testo: una riga lasca, un livello di titolo saltato, una direttiva sconosciuta, un riquadro troppo alto per la sua colonna. Altre riguardano la grafica e vengono dalle **regole di composizione**, descritte nel :ref{id="columns"}, che una configurazione imposta su _allow_, _warn_ o _avoid_. Una regola su _warn_ lascia stare la pagina e aggiunge una voce; su _avoid_ il motore cambia la pagina e non segnala nulla.

## Contrasto

:index{term="contrasto"}La verifica del contrasto misura ogni coppia di colori di testo e di sfondo che il libro usa, compreso il testo di riquadri, didascalie, testatine e slot grafici, e segnala le coppie sotto il livello richiesto: AA o il più severo AAA delle linee guida sull’accessibilità. Può giudicare i colori come li mostra uno schermo, come verranno stampati, o in entrambi i modi. Nel pannello Grafica ogni campo di colore mostra il suo contrasto più basso accanto al campione, così un cambio di palette mostra il suo costo prima che si impagini qualcosa.

La stampa aggiunge un problema che uno schermo non ha mai. Un testo bianco in negativo su una fascia scura si stampa come assenza di quattro inchiostri sovrapposti, e i tratti sottili si chiudono quando il registro della macchina è fuori di un capello. La verifica segnala il testo in negativo troppo piccolo o troppo sottile per la stampa.

## Un colore che la macchina capisce

I colori di una configurazione sono scritti per lo schermo, e sulla strada verso la stampa vanno convertiti nei quattro inchiostri della condizione di stampa: una data carta, una data macchina, un dato standard. Quella conversione è ciò che descrive un **profilo ICC**:index{term="profili ICC"}, e Postext ne porta quindici, da FOGRA39 e FOGRA51 per la carta patinata in Europa a GRACoL e SWOP per il Nord America, con FOGRA39 come predefinito. Un altro profilo si può caricare come file \`.icc\`.

La conversione la fa Postext stesso, nel browser, con un intento di rendering, relativo o percettivo, e la compensazione del punto nero. Anche le immagini si possono convertire, così una fotografia nel PDF è già negli inchiostri della macchina, e un **limite di inchiostro** fissa il tetto della copertura totale dei quattro inchiostri dove la carta non si asciugherebbe. Le impostazioni di stampa non spostano mai una riga: l’impaginazione le ignora, e agiscono solo nel PDF, nell’anteprima di stampa e nel preflight.

Le immagini portano un colore proprio. Una fotografia con profilo Adobe RGB o Display P3 si può leggere attraverso il suo profilo, un lotto che ha perso il profilo attraverso uno che gli si assegna, e un’immagine in scala di grigi si stampa sulla sola lastra del nero, con i toni adattati all’allargamento del punto della macchina. I file TIFF e Photoshop si stampano dai loro pixel, negli inchiostri in cui sono stati separati se sono già in CMYK, mentre lo schermo mostra di ognuno un’anteprima PNG. Il preflight segnala ogni immagine rimasta in RGB, prima che il file parta per la tipografia.

## Tinte piatte e tabella degli inchiostri

Non ogni colore è una miscela dei quattro inchiostri di quadricromia. Una **tinta piatta**:index{term="tinte piatte"} è un inchiostro a sé, un Pantone o un blu aziendale miscelato dal produttore, stampato da una lastra propria: un colore della palette di modello _spot_ nomina l’inchiostro, dà il CMYK a cui somiglia per una prova, e una percentuale, così un retino del 40 per cento dell’inchiostro condivide la sua lastra. Qualsiasi colore può andare in **sovrastampa**, steso sopra ciò che sta sotto invece di risparmiarlo, e un colore scritto in CMYK conserva i suoi valori esatti.

La **tabella degli inchiostri**, in Preparazione per la stampa, dice come gli inchiostri del lavoro arrivano alla tipografia, comunque li chiamino la palette, un SVG o un file importato: il nome della lastra, gli altri nomi che si stampano su di essa, il suo alternativo, e se si stampa come tinta piatta o in quadricromia quando la macchina non ha un gruppo per lei.

## Due inchiostri

Un libro stampato in nero e una tinta piatta, in due tinte piatte o in solo nero nomina le sue lastre in \`print.plates\`, e nient’altro si stampa. Ogni altro colore del progetto grafico viene proiettato sulle lastre che il lavoro ha, come la miscela di una o due che gli si avvicina di più, e il preflight elenca ogni colore che si è spostato troppo. Le immagini si stampano in monotono su una lastra o in bicromia su due, le ombre sulla prima e i mezzitoni sulla seconda, ogni lastra con una curva propria. In un libro in solo nero un’immagine in scala di grigi si stampa sulla sola lastra del nero.

## Inchiostri speciali

Cinque tipi di inchiostro vanno oltre il colore:index{term="inchiostri speciali"}. Un inchiostro **metallizzato** contiene pigmento metallico, oro, argento o rame; una **lamina a caldo** si imprime con un cliché riscaldato dopo la stampa; un inchiostro **fluorescente** è più acceso di qualsiasi miscela in quadricromia; un **bianco coprente** va sotto i colori su carta kraft, cartoncino colorato o film; e una **vernice** è uno strato trasparente su aree scelte, lucida, satinata, opaca o soft touch. In Postext ciascuno è una tinta piatta con una **finitura**. L’impaginazione vede un colore e non sposta mai una riga per lui; il PDF dà a ogni inchiostro una lastra propria, con il bianco e la vernice in sovrastampa, e il preflight ricorda alla tipografia che il bianco va steso per primo e la vernice per ultima.

A schermo ogni inchiostro si dipinge nel suo colore di schermo, e una vernice per niente. Il pulsante **Inchiostri speciali** della vista Canvas passa a una vista con riflessi, dove il metallo e la lamina catturano un fascio di luce e l’inchiostro fluorescente brilla, e a una mappa delle lastre speciali in falsi colori, come le segna una prova di stampa. L’oro delle copertine di questo libro è uno di questi inchiostri, un oro metallizzato :swatch{color="#d8a21b"} su una lastra propria.

:::callout{type="try"}
Apri la vista Canvas sulla copertina di questa guida e premi due volte **Inchiostri speciali**: l’oro dell’occhiello e del filetto cattura la luce, poi si mostra come lastra a sé. Nella vista Folio lo stesso oro riflette la stanza mentre la copertina gira.
:::

## Fustelle

Una **fustella**:index{term="fustelle"} è il lavoro di una forma da taglio in acciaio dopo la stampa: una finestra in una copertina, un foro attraverso i fogli di un cartonato per bambini, angoli arrotondati, un libro tagliato sul profilo di una casa. Le forme appartengono al progetto grafico, un rettangolo, un rettangolo arrotondato, un cerchio, un’ellisse o qualsiasi tracciato, posizionate a partire dal rifilo, e il Markdown ne nomina una solo dove è il contenuto a decidere quali pagine si tagliano, con \`:::diecut{die=window}\`; \`dieCuts.pages\` taglia invece le pagine per numero. La carta ha due facce, così un foro taglia anche il retro del suo foglio, a specchio, e una forma con \`leaves\` prosegue attraverso i fogli successivi nello stesso punto, come mostra la :ref{id="die-cut"}. Il testo si tiene lontano da un foro su ogni pagina che taglia, come si tiene lontano da un’immagine che scontorna.

La pagina stessa si stampa intera. Il fustellatore lavora dalla **linea di fustella**, il contorno di ogni foro, che il PDF traccia su una lastra che la macchina non inchiostra mai e in un livello che chi legge può nascondere, e il preflight avvisa di un foro troppo vicino al rifilo o al dorso, o di un testo rimasto dentro un foro. Il canvas e la vista HTML mostrano attraverso ogni foro le pagine sottostanti, fin dove i fori sono allineati. Nella vista Canvas il pulsante **Linee di fustella** disegna sopra le pagine il contorno di ogni foro, come lo vedrà il fustellatore.

## Il foglio di copertina

:index{term="copertine per la stampa"}La copertina di un libro stampato è un solo foglio piegato intorno alle pagine: quarta, dorso e prima affiancati, con le alette o i rimbocchi di un cartonato. Il dorso è spesso quanto le pagine, e Postext lo misura dal loro numero e dalla carta: una ristampa con più pagine o su un’altra carta ha un dorso diverso, e il foglio si adatta a lui. Ogni versione del libro, brossura o cartonato, ha un foglio e un ISBN propri, e un ISBN valido si stampa come codice a barre sulla quarta.

Il progetto del foglio, con fondo, immagini, riquadri e finiture, fa parte della configurazione; le parole vengono dal libro. Titolo, sottotitolo e autore arrivano alla prima e al dorso dai metadati, e il testo della quarta è un breve documento Markdown: riscriverlo non tocca la grafica, e un titolo corretto non va ricopiato a mano. Il pannello **Copertina** disegna il foglio con le pieghe, le cordonature, le aree di sicurezza e l’abbondanza, avvisa se il dorso è troppo sottile per le scritte ed esporta il foglio in PDF per la tipografia, con i segni di piega.

:::callout{type="try"}
Apri il pannello **Copertina** su questa guida. Il foglio della brossura porta sulla testa della prima l’immagine della prima pagina, sotto una vernice lucida, e sulla quarta il testo dell’ultima pagina. In **File per la tipografia**, **Scarica il PDF del foglio** dà il foglio intero con i segni, e **Scarica la prima di copertina** la sola prima, come immagine per un negozio o un EPUB.
:::

## PDF/X

Le tipografie chiedono il **PDF/X**:index{term="PDF!PDF/X"} perché toglie le congetture. Un file PDF/X dice per quale condizione di stampa è stato fatto, incorpora ogni font, porta i suoi riquadri di rifilo e di abbondanza e lascia fuori tutto ciò che una macchina non può usare, come i link. Postext scrive le due versioni che le tipografie chiedono più spesso. Il PDF/X-1a è quella prudente: solo quattro inchiostri e grigio, niente trasparenze. Il PDF/X-4 conserva le trasparenze ed è oggi la scelta abituale. L’una o l’altra si sceglie in Grafica › Esportazione › Preparazione per la stampa, o con l’opzione \`--pdfx\` della riga di comando.

Un libro per la stampa ha bisogno anche di **abbondanza**:index{term="abbondanza"}: immagini e fasce che escono dalla pagina devono andare qualche millimetro oltre il taglio, così una lama fuori linea di un capello non lascia mai un bordo bianco. Le impostazioni dei segni di taglio aggiungono l’abbondanza e disegnano i crocini agli angoli.

## Il nero

Il testo corrente dovrebbe stamparsi con il solo inchiostro nero, perché il testo composto in quattro inchiostri si sfoca appena le lastre si scostano. Grigi e neri si possono tenere sul solo inchiostro nero, e il nero pieno può andare in **sovrastampa**, steso sopra ciò che sta sotto, così non compare mai un sottile filo bianco intorno a una lettera nera su una fascia colorata. Le grandi campiture nere sono il caso opposto: un solo inchiostro sembra slavato, così un **nero ricco** aggiunge:index{term="nero ricco"} sotto di esso gli altri tre inchiostri, sopra una dimensione che il testo non raggiunge mai.

## Preflight

:index{term="preflight"}Prima che un file vada in macchina, la prestampa esegue un **preflight**: una lettura automatica di ogni pagina rispetto alle regole del lavoro. Postext esegue il proprio ogni volta che un libro è preparato per la stampa, con uno standard PDF/X, un PDF CMYK o i segni di taglio, ed elenca i risultati nel pannello Verifiche, prima quelli critici. Segnala le immagini sotto i 300 pixel per pollice alla loro dimensione di stampa, e sotto i 150 come critiche; le immagini ancora in RGB; i filetti più sottili di un quarto di punto; il testo piccolo in più inchiostri; l’inchiostro oltre il limite; il testo troppo vicino al taglio.

Lo stesso preflight gira fuori dalla Sandbox. Il comando \`check\` della riga di comando esce con un codice di errore quando trova un problema critico, così una catena di pubblicazione può rifiutarsi di spedire un file che tornerebbe indietro dalla tipografia.

**Verifica per la stampa**, nella barra degli strumenti della vista PDF, rilegge il file finito dai suoi stessi byte, come farà il preflight della tipografia: la sua versione e l’identificazione PDF/X, il rifilo e l’abbondanza, i riquadri della pagina, ogni font, incorporato o no, e le lastre di quadricromia e di tinte piatte su cui si stampa. Nel codice la stessa lettura è \`inspectPrintPdf\`.

:::callout{type="try"}
Apri Grafica › Esportazione › Preparazione per la stampa, scegli PDF/X-4 e attiva i segni di taglio. Il pannello Verifiche guadagna un gruppo Preflight; la vista PDF ora disegna l’abbondanza e i segni intorno a ogni pagina.
:::

## Una bozza a schermo

L’**anteprima di stampa** mostra:index{term="anteprima di stampa"} le pagine come le stamperà la macchina. Ogni colore viene separato attraverso il profilo del lavoro e ridisegnato sul bianco della carta, neri ricchi compresi; un libro in scala di grigi si mostra nel solo inchiostro nero. È un interruttore nella barra degli strumenti della vista Canvas, condiviso con la vista Folio, dove le pagine si possono vedere anche sulla carta su cui il libro verrà stampato.

## Il PDF accessibile e quello stampato

Il PDF per la stampa e il PDF per chi legge possono essere lo stesso file. La struttura taggata che rende accessibile un PDF, descritta nel :ref{id="output"}, convive senza conflitti con le regole del PDF/X; cadono solo i link, perché uno standard di stampa non li ammette. Basta quindi esportarlo una volta.

# Il libro in 3D {lead="Un’impaginazione è un insieme di pagine, ma un libro è un oggetto: carta di una certa grammatura e di un certo colore, una rilegatura che si apre in un certo modo, uno spessore che la mano avverte. La vista Folio mostra le pagine come quell’oggetto, prima che si stampi qualcosa." summary="La vista Folio, le carte, le rilegature, le copertine e la luce"}

Le bozze a schermo sono piatte. Una doppia pagina vista come due rettangoli non dice nulla di come starà il libro aperto su una scrivania: se la piega della rilegatura inghiotte il margine interno, se una tavola su carta lucida cattura la luce, se trecento pagine di carta avorio fanno un blocco troppo spesso per la rilegatura. La vista **Folio** risponde a queste domande con le pagine che Postext ha già composto. Mostra il libro rilegato, aperto su una superficie, illuminato, con fogli che si curvano e girano sotto la mano.

Niente, in questa vista, è una seconda impaginazione. Le pagine sono quelle che dipinge il canvas, disegnate ai pixel esatti dello schermo, così il testo in Folio è nitido come nella vista Canvas e identico riga per riga. Ciò che Folio aggiunge è tutto quello che sta intorno alle pagine: la carta, la rilegatura, le copertine, la scrivania e la luce. Tutto questo viene da una sola parte della configurazione, \`folio\`, che l’impaginazione non legge mai. Cambiare la carta o la rilegatura ridisegna subito il libro e non sposta mai una riga.

## Girare le pagine

:index{term="Folio"}Una pagina si gira come si gira una pagina: prendila per il bordo e portala dall’altra parte. Se la lasci andare oltre la metà, ricade sull’altro lato; se la lasci prima, torna indietro. Anche un clic su una pagina la gira, in avanti sulla pagina di destra e indietro su quella di sinistra, e lo stesso fanno le frecce della barra degli strumenti e i tasti freccia, Pagina su e Pagina giù, Inizio e Fine quando il libro ha il focus. Il campo della pagina, nella barra degli strumenti, accetta un numero di pagina e porta il libro a quella doppia pagina.

Ogni foglio si piega secondo la sua carta. La sottile carta bibbia si arrotola in una curva stretta e lascia trasparire la stampa del retro; il cartoncino gira con un arco ampio; il cartone, come in un libro cartonato per bambini piccoli, gira come una lastra rigida sulla sua cerniera. Anche le copertine girano come piatti rigidi. Un salto di più di dieci pagine non le gira una a una: il blocco di pagine intermedio si solleva come un’unica lastra, spessa quanto quelle pagine, e si posa sull’altro lato.

Anche la vista si può muovere. Un trascinamento con il tasto destro del mouse ruota intorno al libro, fino a un angolo radente, per guardare il dorso, il taglio anteriore o lo spessore del blocco, e si può fare anche mentre alcuni fogli stanno ancora girando. La vista resta dove l’hai lasciata finché **Reimposta la vista** non la riporta all’angolo indicato dalle impostazioni. In una finestra stretta il libro mostra una pagina alla volta, girando comunque il foglio sopra il dorso; quando il sistema chiede di ridurre il movimento, le doppie pagine cambiano senza l’animazione del foglio.

Quattro pulsanti della barra degli strumenti, o i tasti H, O, S e M, scelgono che cosa fa il puntatore sul libro: girare le pagine a mano, ruotare la vista (ciò di cui un trackpad o un tablet ha bisogno al posto del trascinamento con il tasto destro), selezionare il testo oppure reggere una lente d’ingrandimento. La selezione funziona sulle pagine così come si vedono, inclinate o ruotate, come nella vista Canvas: un clic mette il cursore nell’editor su quella parola, un trascinamento seleziona, un doppio clic prende una parola, e un link si segue. Funziona anche nell’altro senso: il cursore e la selezione dell’editor sono disegnati sulle pagine, e spostare il cursore su una pagina che non è in vista porta il libro fino a lei.

La **lente d’ingrandimento** si tiene sopra il libro dove sta il puntatore, o appena sopra il dito su uno schermo tattile: una lente rotonda dal bordo nero che mostra la pagina come la vede l’occhio, illuminata e curva com’è, ingrandita di più al centro. La rotellina e i tasti più e meno cambiano l’ingrandimento, da una volta e mezza a dieci, ed Esc la mette via. Con la lente si legge una nota o il microtesto di una figura senza lasciare la vista.

I video si riproducono sulla pagina. In modalità sfoglio, un clic sull’immagine di anteprima di un video lo avvia lì, e il video continua a scorrere mentre il foglio gira. Un altro clic lo mette in pausa, avviarne un altro ferma il primo, e un video si ferma quando il libro si posa su una doppia pagina che non lo mostra più. Un video impostato per partire da solo comincia la prima volta che la sua doppia pagina è in vista. I video di YouTube e Vimeo non si possono disegnare dentro una pagina: un clic su uno di essi gira il foglio, e il video si apre nella sua pagina, dove si può guardare per intero.

:::callout{type="try"}
Apri la scheda Folio su questa guida, gira qualche pagina trascinandone gli angoli, poi ruota il libro trascinando con il tasto destro per vederne il titolo sul dorso. Reimposta la vista lo rimette a posto.
:::

## Carta

La carta si sceglie come la ordinerebbe un tipografo: per **tipo**, il genere di carta, e per **grammatura**, il suo peso in grammi per metro quadrato. Ogni tipo porta con sé i valori che gli sono propri, elencati nella :ref{id="paper-stocks"}, e ognuno si può cambiare per conto suo: una carta usomano da 70 grammi anziché da 80, una carta non patinata in una tinta più calda o un po’ più trasparente.

Lo spessore deriva da due numeri. La **mano** di una carta, in centimetri cubi per grammo, dice quanto spazio occupa un grammo di quella carta; la grammatura moltiplicata per la mano dà lo **spessore** di un singolo foglio, in micrometri. Il blocco di un libro è il numero dei suoi fogli moltiplicato per quello spessore, ed è per questo che le stesse trecento pagine fanno un volume sottile su carta patinata e uno grosso su una carta usomano voluminosa. Folio conta l’intero libro, così un capitolo mostrato da solo sta comunque tra le pagine che lo precedono e lo seguono, al loro spessore reale.

La superficie ha tre impostazioni. La **finitura** dice se la carta è non patinata, con le sue fibre e senza lucentezza, oppure patinata e calandrata opaca, satinata o lucida, e allora riflette l’ambiente. La **texture** è il rilievo: liscia, la grana fine della pergamena, la trama uniforme della carta velina, le linee della carta vergata, una telatura goffrata o i segni irregolari del feltro; la sua intensità si può abbassare o alzare. La **tinta** è il colore della carta prima della stampa, bianco, naturale o avorio, e la **trasparenza** lascia apparire debolmente la stampa del retro sulla carta sottile, sempre meno man mano che la carta diventa più pesante e più opaca. Un giornale non ha bisogno di nulla di tutto questo: un libro in formato da quotidiano, broadsheet, berlinese o tabloid, sta sulla scrivania come carta di giornale piegata, a meno che le sue impostazioni non scelgano un’altra carta e un’altra rilegatura.

## Rilegature e copertine

Sono disponibili cinque rilegature. Un **cartonato** ha la copertina rigida, con i piatti leggermente più grandi delle pagine. Una **brossura fresata** ha il dorso fresato e incollato, e si apre meno piatta. Una **brossura cucita** tiene le segnature cucite sotto una copertina morbida e si apre più facilmente. Una rilegatura **lay-flat** si apre del tutto, senza che le pagine si incurvino verso il dorso. Un fascicolo **a punto metallico** è fatto di fogli piegati e graffati lungo la piega, come una rivista o un programma di sala, e non ha un dorso piatto. Un libro spesso si apre come si apre un libro spesso, con il dorso che si alza tra i due blocchi di pagine. Un libro rilegato a destra, arabo oppure cinese o giapponese composto in verticale, si presenta specchiato, con il dorso a destra, e i suoi fogli e i tasti freccia girano nell’altro senso.

Le copertine vengono da una di due fonti. Per impostazione predefinita Folio disegna una **coperta** intorno alle pagine, in tela, cartoncino o pelle e nel colore della copertina. Quando il documento ha già le sue copertine, come questa guida, possono essere **le pagine stesse del documento**: la prima pagina diventa la copertina anteriore e l’ultima, quando cade su una pagina sinistra, la quarta di copertina. Il libro allora resta chiuso sulla copertina finché chi legge non lo apre, la copertina gira come un piatto rigido, e girare l’ultimo foglio richiude il libro.

Il dorso può portare un’immagine. Qualsiasi immagine o SVG del pannello **Risorse** si può stampare sul dorso, vista come si vede un dorso su uno scaffale, con la testa in alto e la copertina anteriore a destra; viene scalata per coprire tutto il dorso, quindi conviene che lasci un po’ di spazio ai bordi. Un fascicolo a punto metallico non ha un dorso su cui stampare. L’immagine viaggia con le risorse del libro nel suo file .postext, e compare ogni volta che la vista ruota fino al dorso. Nel codice è l’impostazione \`folio.binding.spineImage\`.

## Tavole su un’altra carta

Spesso i libri cambiano carta per qualche pagina: una sezione di tavole a colori su carta patinata in un romanzo stampato su carta usomano, un divisorio in cartoncino, qualche foglio di carta colorata. In Postext è un contenitore nel testo:

:::callout{type="note" title="Una sezione di tavole"}
\`:::paper{type=coatedGloss grammage=130}\` apre la sequenza e \`:::\` la chiude. Tutto ciò che sta in mezzo si stampa su quella carta.
:::

Una carta copre fogli interi, così il contenuto della sequenza comincia su una nuova pagina e anche ciò che la segue comincia su una nuova pagina. Ogni pagina composta dentro la sequenza porta con sé la sua carta nell’impaginazione, e la vista Folio disegna quei fogli con il colore, la superficie, lo spessore e la rigidità di quella carta; canvas, HTML e PDF li compongono come qualsiasi altra pagina. Gli attributi omessi seguono la carta del libro, e una sequenza dentro un’altra sovrascrive solo ciò che imposta.

## La scrivania e la luce

Il libro poggia su una **superficie**: rovere, noce, lino, feltro, cuoio, marmo, un colore uniforme, o niente del tutto, il che lascia vedere lo sfondo della pagina. Ogni superficie è una texture fotografata, e una tinta può ricolorarle tutte. Cinque **luci** creano la scena: uno studio, la luce del giorno, una lampada da lettura, un cielo coperto e la notte. Ognuna è una coppia: l’ambiente che la carta patinata e lucida riflette quando un foglio gira, e una luce principale che proietta le ombre del blocco e di una pagina sollevata sulle pagine sottostanti. L’**esposizione** schiarisce o scurisce la scena, e le ombre si possono disattivare su un computer lento. L’**inclinazione** stabilisce quanto la vista si discosta dalla verticale, fino a settanta gradi, e la **rotazione** quanto gira intorno al libro; Salva come vista predefinita memorizza entrambe così come le vedi.

Questa guida è una brossura fresata, con il titolo sul dorso, su carta patinata lucida da 170 grammi, posato su un tappetino di feltro blu in luce da studio. Le sue copertine sono la sua prima e la sua ultima pagina, così si apre sulla copertina e si chiude quando gira l’ultimo foglio. Tutto questo si trova nel gruppo **Folio** del pannello **Grafica**, e nulla in quel gruppo cambia una sola riga delle pagine.

## Inchiostri e fori in mano

Folio mostra gli inchiostri speciali come li mostrerebbe la carta sotto le sue lampade. Un inchiostro metallizzato e una lamina riflettono la stanza come metallo tinto del loro colore, la lamina quasi come uno specchio, ed è così che l’oro della copertina di questa guida cattura la luce. Un inchiostro fluorescente brilla più della carta, un bianco coprente copre il tono di un cartoncino kraft, e una vernice lucida cattura i riflessi quando un foglio gira, dove una soft touch li toglie. Un foro fustellato mostra le pagine sottostanti, fin dove i fori sono allineati, con la parete del taglio lungo il bordo; resta aperto mentre il foglio gira e dopo che si posa, e gli angoli arrotondati e un libro sagomato si tagliano su ogni foglio.

## Dove funziona Folio

Folio disegna con WebGL2, la grafica tridimensionale del browser, con una texture per ogni lato di ogni pagina dipinta. Dipingere solo le doppie pagine intorno a quella aperta riduce la memoria di un libro lungo a quella di poche pagine, ma un telefono concede comunque a una scheda del browser meno memoria di quanta ne serva a un libro, così la Sandbox offre la scheda Folio su computer e tablet e la omette sui telefoni e nei browser senza WebGL2. Su un telefono le altre viste restano: il canvas, l’HTML e l’EPUB si leggono nella pagina, e il PDF si apre nel lettore del sistema. Il libro non cambia per questo: sono le stesse pagine, e le sue impostazioni di carta e di legatura lo aspettano per il giorno in cui lo si apre su un computer o su un tablet, dove la scheda Folio c’è.

:::callout{type="note" title="Nel codice"}
Il visualizzatore è un pacchetto a sé, _postext-folio_, costruito su three.js. \`createFolioFromDocument(container, doc)\` mostra un documento impaginato come un libro; \`setDocument\` mostra l’impaginazione successiva nella stessa pagina, \`setAppearance\` cambia la carta, la rilegatura o la luce, e \`resetView\` riporta la vista all’inizio. \`createFolio\` fa lo stesso con qualsiasi insieme di immagini di pagina. Quando il libro non serve più, \`dispose\` lo toglie dalla pagina e libera la scena tridimensionale che lo disegnava.
:::

Lo stesso pacchetto sfoglia le pagine delle [ricette del Ricettario](https://postext.dev/it/cookbook), e può stare in qualsiasi pagina web che voglia presentare un libro come un libro: il catalogo di un editore, una bozza inviata a un autore, un’anteprima prima che l’ordine parta per la tipografia.

## Folio e le altre viste

Folio legge la stessa impaginazione del canvas. Una correzione nel pannello Testo arriva sul foglio appena la pagina è stata ricomposta: si ridipingono soltanto i lati cambiati, e il libro resta aperto dov’era. Carta, rilegatura e luce stanno fuori dall’impaginazione, quindi provare un’altra carta non chiede di reimpaginare nulla, e il PDF che va in tipografia è lo stesso file, prima e dopo.

Questa vista aggiunge l’oggetto. Lo spessore del blocco nasce dal numero dei fogli e dallo spessore della carta, così cento pagine in più si vedono subito, e una carta più pesante si riconosce da come ricade il foglio. Una doppia pagina con un’immagine a cavallo del dorso si può giudicare nella piega, dove si curverà davvero, e un margine che sembra generoso sulla pagina piatta può rivelarsi troppo stretto quando la pagina si incurva verso la rilegatura. A queste domande rispondeva un tempo il menabò stampato, e ora un editore può porle prima di pagarne uno.

# Strumenti intorno al motore {#tools lead="La Sandbox è una delle porte d’ingresso a Postext. Una riga di comando compone libri da un terminale, un formato di file li trasporta interi, i documenti Word entrano ed escono, e gli agenti possono lavorare nella Sandbox o portare un libro dal suo PDF." summary="La riga di comando, il file .postext, Word, WebMCP e la skill di porting"}

Il motore al centro di questo libro è una libreria, e una libreria si può chiamare da qualsiasi luogo. La Sandbox è il posto più visibile in cui gira, ma un editore con un catalogo da produrre, uno sviluppatore con una pipeline di build o un assistente a cui si chiede di comporre un manoscritto hanno bisogno ciascuno di un’altra porta. Questo capitolo le percorre, dal terminale agli agenti.

## La riga di comando

:index{term="riga di comando"}**postext** è un programma per il terminale che trasforma un libro in un PDF, un EPUB, HTML, immagini di pagina o un documento Word, senza browser. È un solo file per sistema, per macOS, Linux e Windows, scaricabile dalle [release del progetto](https://github.com/drnachio/postext/releases), oppure via npm come _postext-cli_. Tutto ciò che gli serve viaggia al suo interno: il motore, una libreria di disegno, un sagomatore di testo, i profili ICC del capitolo sulla stampa e due famiglie di font. Gli altri font si scaricano una volta da Google Fonts o da una cartella che indichi e si tengono in una cache; i font installati sul computer non si usano mai, così un libro si compone allo stesso modo su ogni macchina.

Il programma legge un file \`.postext\`, una cartella che contiene un libro, o file Markdown sciolti presi come capitoli nell’ordine dei loro nomi. Ogni output ha il suo comando: \`pdf\`, \`epub\`, \`html\`, \`image\` e \`images\`, \`docx\`. Le opzioni coprono ciò che la Sandbox offre nei suoi pannelli: uno standard PDF/X e un profilo, un EPUB fisso o fluido, una singola pagina o un intervallo di pagine nella numerazione che il libro stampa, una risoluzione, un’anteprima di stampa. \`--set\` cambia qualsiasi impostazione per una sola esecuzione, \`--locale\` sceglie un’edizione e \`--chapters\` una parte del libro. \`--design\` compone un libro in un file di progetto o nel progetto grafico di un altro libro, \`--composition\` nelle regole di una tradizione, \`--hyphenation-exceptions\` aggiunge un file di parole da non dividere, e \`--die-line\` tiene o toglie la linea di fustella di un libro fustellato. \`idml\` scrive un pacchetto InDesign e \`import-idml\` ne legge uno.

:::callout{type="note" title="Da un manoscritto a un PDF"}
1. \`postext pdf book.postext\` scrive il libro in PDF
2. \`postext images book.postext --pages 12-15 --dpi 200\` disegna quattro pagine come immagini
3. \`postext check book.postext --strict\` fallisce a ogni avviso
4. \`postext build book/ --watch\` ricompone il libro ogni volta che si salva un capitolo
:::

Due comandi servono all’automazione. \`check\` impagina il libro e segnala ciò che segnalerebbe il pannello Verifiche, con il preflight quando il libro è preparato per la stampa, e termina con un codice di errore che uno script può controllare. \`build --watch\` tiene aperto un libro e lo ricompone quando un file cambia, così un editor e un visualizzatore PDF affiancati si comportano come la Sandbox. Su un normale portatile un romanzo illustrato di 140 pagine si compone e si scrive come PDF in una decina di secondi. E \`pip install postext\` fa dello stesso programma una libreria Python: le sue funzioni prendono le opzioni del comando, tra cui \`design\`, \`idml\` e \`import_idml\`, e la prima che si esegue scarica l’eseguibile per il suo sistema. \`cargo add postext\` fa lo stesso in Rust, con un builder per comando.

## Un libro in un file

:index{term="formato di file (.postext)"}Un file **.postext** è un libro impacchettato per il viaggio: un archivio zip con i capitoli in Markdown, la configurazione, le risorse, i font e un manifesto che li tiene insieme. Può portare anche l’impaginazione già calcolata, così un libro si apre impaginato e la prima pagina compare prima che il motore abbia composto una riga. La Sandbox scarica un libro in questo formato dal pannello Libri e ne apre uno dallo stesso posto; la riga di comando lo legge e lo scrive.

Un file può contenere più lingue, ciascuna con i suoi capitoli, le sue risorse e le sue impostazioni, come descrive il :ref{id="languages"}. I programmi leggono e scrivono il formato attraverso una piccola interfaccia del motore, \`openBundle\`, \`createBundle\` e \`buildBundle\`, che impagina tutti i capitoli di un pacchetto come un solo libro, con contatori e numeri di pagina continui. Un file creato da una versione di Postext si apre nella successiva: il manifesto registra la versione delle impostazioni con cui è stato scritto.

## Documenti Word

:index{term="documenti Word"}La maggior parte dei manoscritti arriva come file Word. Il pannello Testo importa un .docx nel browser, e apre una finestra prima che cambi qualcosa. Prima giudica il documento: _ben strutturato con gli stili_ quando l’autore ha usato gli stili di paragrafo, _in parte strutturato_, o _nessuno stile_ quando ogni titolo è stato messo in grassetto a mano. Poi mostra come verrà letto ogni stile di Word, come livello di titolo, stile di paragrafo, elenco, citazione o testo semplice, e permette di cambiarne uno qualsiasi; le scelte si possono salvare come modello e usare per il prossimo manoscritto dello stesso autore o della stessa casa editrice.

Immagini e tabelle diventano risorse, le note a piè di pagina diventano note, i campi di indice di Word diventano marche di indice e le sue equazioni diventano matematica. L’importazione può sostituire il capitolo corrente, aggiungere nuovi capitoli dopo di esso o sostituire l’intero libro, tagliato ai suoi titoli di primo livello.

Il viaggio va anche nell’altro senso. **Esporta in Word** scrive un capitolo o l’intero libro in uno di due modi: _semantico_, solo il contenuto negli stili semplici di Word, per chi corregge le parole, oppure _impaginato_, lo stesso testo modificabile composto con il progetto grafico del libro fin dove Word lo consente, con i suoi caratteri incorporati. Gli stili di paragrafo e di carattere diventano stili di Word, e ciò per cui Word non ha una struttura viaggia come sorgente Postext. Entrambi si aprono in Word e in Google Docs, e il file corretto ritorna: ogni modifica va dove il suo testo è nato, e l’importazione elenca ciò che non ha potuto prendere, come un numero che il libro stampa da sé.

## InDesign

Un libro va in InDesign:index{term="InDesign"} e ne torna come pacchetto **IDML**. L’esportatore impagina il libro come fa il PDF e ne scrive le pagine perché un grafico le rifinisca: il testo corrente concatenato attraverso una cornice per colonna, come in un libro composto in InDesign, le testatine e i numeri di pagina sulle pagine mastro, le glosse ancorate accanto ai paragrafi che fronteggiano, e ogni riga che finisce dove l’ha finita Postext, a meno che non si chieda a InDesign di ricomporre i paragrafi. Le immagini possono andare in una cartella \`Links\` accanto al pacchetto e i font in \`Document fonts\`, dove InDesign li trova; una famiglia che il libro non può ridistribuire resta fuori.

L’esportazione è fatta per il lavoro che uno studio fa per ultimo. Con \`--lines keep\`, il valore predefinito, InDesign mostra le stesse righe del PDF, così un grafico che sposta una didascalia o un’immagine non cambia nient’altro; con \`--lines reflow\` il compositore di InDesign ricompone i paragrafi, per un libro che verrà finito lì. Le pagine stanno in doppie pagine quando i margini sono speculari, gli stili di paragrafo e di carattere conservano i nomi del libro, le tabelle diventano tabelle di InDesign, e formule in linea, musica e campioni di colore diventano oggetti ancorati. I testi da destra a sinistra e verticali si scrivono come quelli propri di InDesign. Ciò che InDesign non sa mostrare come l’ha composto Postext, come la cornice arrotondata di una tabella o i punti di enfasi nel testo verticale, finisce tra gli avvisi. Nella Sandbox l’esportazione è nell’intestazione del pannello Testo; nel codice è il pacchetto _postext-idml_.

Esportare non è un porting al contrario. Il file \`.idml\` contiene le pagine che Postext ha impaginato, e le regole che le hanno impaginate restano nel libro: un nuovo corpo si imposta in Postext e si esporta di nuovo, mentre una modifica fatta a mano in InDesign torna attraverso l’importatore.

:::callout{type="note" title="Verso InDesign e ritorno"}
1. \`postext idml book.postext -o book.idml --images link --fonts\` scrive il pacchetto
2. \`postext import-idml book.idml --report --json\` elenca ciò che contiene un documento
3. \`postext import-idml package.zip -o book.postext --layout flow\` porta dentro un libro impacchettato come libro a testo continuo
:::

## Da InDesign a Postext

L’importatore legge un \`.idml\`, o un pacchetto InDesign zippato con i suoi font e le immagini collegate, come nuovo libro, dal pannello Libri o con \`import-idml\`. Copia ciò che il documento contiene e chiude il suo rapporto con un verdetto: _fedele_, _approssimato_ o _con perdite_. Un libro esportato da Postext torna come il libro a testo continuo che era, con paragrafi, titoli, riquadri e figure dove stavano; solo le forme che il suo progetto grafico disegna su ogni pagina restano da ridisegnare. Nella Sandbox una finestra mostra ciò che il documento contiene, le pagine, i testi, i font, le immagini e le tabelle, prima che si crei qualcosa.

Scegliere un’impaginazione è scegliere che cosa sarà il libro. Come **pagine composte**, ogni pagina tiene le sue cornici dove il documento le ha, una catena di cornici concatenate resta una catena, e il risultato va bene per un manifesto, un modulo o un opuscolo che non cambierà. Come **libro a testo continuo**, i testi scorrono in ordine di lettura sotto gli stili di paragrafo del documento e Postext fa le pagine, il che va bene per un romanzo o un saggio; una copertina o una pagina di parte al suo interno resta una pagina composta, e una pagina il cui testo comincia sotto una fascia o un’immagine diventa un’apertura di capitolo con una grafica sua. Lasciato a scegliere, l’importatore ne prende una e ne dà la ragione.

Un \`.idml\` non porta né i suoi font né le immagini collegate. La finestra chiede le immagini, abbinate per nome di file, ed elenca i font di cui il libro ha bisogno; un pacchetto zippato fatto con il comando **Pacchetto** di InDesign porta entrambi, e una raccolta di font al suo interno si divide nei caratteri che il testo usa. Le tabelle conservano le celle unite e le righe di intestazione, ruby e segni di enfasi conservano i loro caratteri, e il testo che scorreva intorno a una cornice continua a farlo. Ciò che InDesign fa e Postext non sa fare, il testo su un tracciato, uno stile GREP o un effetto di trasparenza, diventa una voce del rapporto, con un conteggio e un esempio.

L’IDML conserva il testo e le cornici, non le righe in cui InDesign li ha spezzati, così Postext ricompone le righe con il proprio compositore, e di rado una riga finisce sulla stessa parola. Ciò che dovrebbe coincidere è quali parole cadono su quale pagina, e nei documenti fatti in InDesign su cui l’importatore viene provato ne coincide dall’87 al 100 per cento.

Per un libro che si vuole tenere, modificare o tradurre, la skill di porting è la strada migliore. Legge l’\`.idml\` insieme al PDF stampato, ai font e alle illustrazioni, ricava le regole che il grafico ha seguito, una griglia, i ruoli dei caratteri, le aperture, dove vanno riquadri e figure, e ricostruisce il libro a partire da esse con il testo libero di scorrere. Può eseguire prima l’importatore, per un inventario in pochi secondi, e poi ne sostituisce le cornici con regole.

## Agenti nella Sandbox

Un assistente capace di usare un browser può usare anche la Sandbox, attraverso **WebMCP**:index{term="WebMCP"}, una proposta di standard web per le pagine che offrono strumenti agli agenti. Mentre è aperta, la Sandbox ne offre più di sessanta: leggere lo stato del libro, modificare un capitolo, trovare e sostituire in tutto il libro, cambiare un’impostazione, provare un progetto grafico, aggiungere una risorsa, disegnare una pagina come immagine, leggere gli avvisi, importare un documento InDesign, esportare un PDF, annullare. Un agente a cui si chiede di stringere un capitolo può modificarne il testo, guardare la pagina che ne è uscita e riprovare, e ogni modifica che fa è sullo schermo e nella cronologia degli annullamenti.

Gli strumenti che distruggono lavoro, come cancellare un capitolo, una risorsa o un libro, sono segnati come rischiosi, così il browser chiede alla persona prima di eseguirli.

## Portare un libro con un agente

Portare un libro esistente in Postext è soprattutto questione di leggerne la grafica: il formato, i margini, le colonne, i corpi, il modo in cui si aprono i capitoli e stanno le figure. La skill **postext-port**:index{term="skill postext-port"} insegna a un agente a farlo a partire da ciò che l’editore ha: un PDF, un file Word o InDesign, un EPUB, LaTeX, HTML o pagine scansionate. Per un libro fatto in InDesign, la fonte migliore è la cartella che crea il comando **Pacchetto** di InDesign, con l’IDML e il PDF di stampa spuntati. La skill fa l’inventario della fonte, misura le pagine, propone una scheda tecnica, scrive la configurazione e i capitoli, e poi controlla il proprio lavoro: disegna come immagine ogni pagina che compone e la confronta con l’originale finché non coincidono.

La skill si installa con un solo comando in qualsiasi agente che legga skill, e in Claude Code come plugin. Conosce le scritture di questo libro: libri cinesi e giapponesi composti in verticale, libri arabi composti da destra, fumetti riletterati in un’altra lingua, libri di testo costruiti su pagine composte, e gli inchiostri speciali e le fustelle di un lavoro di tipografia.

# Roadmap e comunità {lead="Postext è giovane e aperto. La pipeline principale, il formato del documento e il sistema di configurazione sono già disponibili; ciò che viene dopo si decide in pubblico." summary="A che punto è il progetto e come partecipare"}

Postext non cerca di essere una piattaforma documentale universale. Punta a essere un ottimo motore di impaginazione editoriale per il web, e mantiene un perimetro ristretto perché il nucleo possa restare affilato. La sua ambizione a lungo termine è diventare il motore di impaginazione di riferimento per i contenuti editoriali sul web: qualcosa che editori, riviste, piattaforme di libri e team di sviluppo possano adottare e su cui possano costruire.

## A che punto è il progetto

Il lavoro è organizzato in quattro fasi, riassunte nella :ref{id="development-phases"}. Non sono traguardi rigidi; descrivono l’ordine in cui le funzionalità diventano abbastanza stabili per la produzione.

Le prime due fasi sono sostanzialmente complete: il modello dei dati, il parser e il livello di misurazione, il formato del documento, il motore delle colonne con il bilanciamento, gli elementi flottanti e le tabelle, e il meccanismo del libro fatto di capitoli, parti, indice e testatine. La terza fase ha consegnato il suo nucleo (divisione ottimale in righe con penalità editoriali, sillabazione in ventuno lingue, matematica, note a piè di pagina e note di fine capitolo, citazioni, un indice analitico, cinese e giapponese composti in orizzontale e in verticale, arabo composto da destra a sinistra con giustificazione a kashida, pagine composte, fumetti, musica, esercizi e testo che scorre intorno alle immagini) e ha ancora aperte le note a margine. La quarta, l’output, ha prodotto canvas, HTML, un PDF taggato pronto per la stampa, libri EPUB 3 e corsi SCORM, insieme al worker, alla Sandbox con i suoi preset, alla vista Folio, che mostra un’impaginazione come un libro stampato, a una riga di comando che compone libri senza browser e a un esportatore e un importatore per InDesign.

Ciò che ancora manca conta quanto ciò che è già disponibile. Le **note a margine** hanno un posto nel modello dei dati ma non vengono ancora impaginate. Il testo non scorre ancora su entrambi i lati di un’immagine, il coreano si compone con le regole del cinese anziché con le sue, e la riga di comando sagoma il testo senza le forme proprie di ogni lingua che applica un browser, così di tanto in tanto una riga può andare a capo su una parola diversa da quella della Sandbox. Sono questi i prossimi problemi da risolvere, e quelli in cui l’aiuto conta di più. La tabella delle fasi li elenca nella sua ultima colonna, tra ciò che resta aperto.

## Come partecipare

Il progetto vive su [GitHub](https://github.com/drnachio/postext), e ogni conversazione avviene apertamente: le **issue** per bug, richieste e compiti concreti; le **pull request** per il codice, revisionate in pubblico; le **[discussioni](https://github.com/drnachio/postext/discussions)** per le idee, le questioni di progettazione e tutto ciò che non è ancora abbastanza concreto da diventare una issue. Le issue etichettate _good first issue_ sono il modo più facile per cominciare.

Il percorso abituale dall’idea al codice è breve: una issue descrive il problema, una discussione stabilisce l’approccio quando ce n’è più d’uno, una pull request lo implementa, e la modifica viene unita al ramo di sviluppo e rilasciata da lì. Aprire una issue prima di una pull request corposa fa risparmiare tempo a tutti, perché ci si può accordare sull’approccio prima di scrivere il codice.

## Dove l’aiuto conta

Ogni parte del progetto accoglie chi vuole contribuire. Il **motore** ha problemi profondi (divisione in righe, bilanciamento, numerazione, collocazione degli elementi flottanti) e altri più accessibili nei test e nei benchmark. Il **backend PDF** ha l’incorporazione dei font, la gestione del colore e l’accessibilità. La **Sandbox** ha i suoi pannelli, i suoi editor e le sue traduzioni, organizzate in modo che ogni stringa dell’interfaccia si aggiunga allo stesso modo in ogni lingua. La **grafica e la tipografia** hanno bisogno di persone che conoscano le tradizioni editoriali, soprattutto quelle delle scritture che il motore non serve ancora bene. E la **documentazione** e le sue traduzioni, oggi in inglese, spagnolo, catalano, francese, tedesco, italiano, greco, russo, portoghese del Brasile, cinese semplificato, giapponese e arabo, sono aperte a chiunque sappia spiegare le cose con chiarezza.

Il primo passo migliore è piccolo: leggi la guida per chi contribuisce nel repository, presentati nelle discussioni, scegli una issue etichettata _good first issue_ o traduci una pagina della documentazione. I passaggi pratici, cioè clonare il repository, installare le dipendenze ed eseguire i test, sono descritti nel file CONTRIBUTING.md.

La maggior parte dei contributi non richiede di scrivere codice:

- **Segnala i problemi** con un esempio minimo del documento e della configurazione, così chi lo riceve può riprodurlo nella Sandbox
- **Condividi le tue impaginazioni**, e trasformale in preset da cui altri possano partire
- **Migliora la documentazione** con tutorial, esempi e spiegazioni
- **Traduci** l’interfaccia e la documentazione in nuove lingue
- **Porta competenze tipografiche**, soprattutto per scritture e tradizioni ancora poco servite
- **Contribuisci con il codice** al motore, ai renderer o alla Sandbox

## Che cosa resterà fuori

Ci sono cose che Postext di proposito non diventerà, e dirlo fa parte del mantenere onesto il progetto. Non sarà un elaboratore di testi: non è previsto di modificare la pagina direttamente, perché la pagina è il risultato delle regole, non il loro punto di partenza. Non caricherà i font da solo, perché il caricamento dei font riguarda la pagina che lo incorpora. E non crescerà fino a diventare una piattaforma documentale generica, con archiviazione, collaborazione e flussi di pubblicazione, quando altri strumenti fanno bene queste cose e Postext può esservi incorporato.

Altre cose semplicemente non sono ancora state fatte. La collaborazione in tempo reale, cioè condividere una sessione dal vivo tramite un link, è nell’elenco delle idee per la Sandbox, e le note a margine sono una questione di grafica quanto di tecnica.

## Licenza

:index{term="licenza"}Postext è pubblicato con **licenza MIT**: il motore, i generatori PDF ed EPUB, il visualizzatore Folio e la Sandbox si possono usare, modificare e incorporare in progetti aperti come in progetti chiusi, commerciali o no, purché la nota di licenza accompagni il codice. I caratteri di questo libro sono font aperti serviti da Google Fonts, i diagrammi fanno parte del sorgente della Sandbox, e il testo di questa guida appartiene al progetto e a chi vi ha contribuito.

## Valori

Tre valori guidano il progetto, e sono fatti per essere usati, non incorniciati: quando due buone idee tirano in direzioni diverse, sono il criterio con cui si sceglie.

_La cura del progetto prima della velocità._ La tipografia ha secoli di sapere accumulato, e il motore dovrebbe onorarlo anziché reinventarlo male. Una funzionalità arriva quando fa la cosa giusta su una pagina vera, non quando si limita a funzionare in una demo; una regola presa in prestito dalla stampa viene studiata nei libri che la usano prima di diventare un’opzione. Così alcune funzionalità richiedono più tempo. Quelle che escono non vanno ritirate.

_La chiarezza prima dell’astuzia._ Codice, configurazione e documentazione devono essere facili da leggere, da modificare e da spiegare. Un’opzione che richiede un paragrafo di avvertenze è il segno che il progetto non è ancora finito; una funzione che solo il suo autore sa seguire non sopravvivrà alle sue vacanze. La configurazione mantiene unità reali e nomi semplici, il formato del documento resta leggibile in qualsiasi editor, e le decisioni del motore si possono sempre ricondurre a una regola che qualcuno sa indicare.

_La collaborazione prima del territorio._ Le decisioni si prendono in pubblico, in issue e discussioni che chiunque può leggere e a cui chiunque può partecipare, e nessuna parte del codice appartiene a una sola persona. Ogni contributo viene riconosciuto (codice, documentazione, traduzioni, segnalazioni di bug, consigli tipografici e i libri di esempio che mostrano che cosa sa fare il motore), perché un motore di impaginazione per tutti può essere costruito solo da molte persone.

Se qualcosa di tutto questo ti parla, il repository è il passo successivo. Apri una issue, fai una domanda nelle discussioni, o cambia qualcosa in questo libro e guarda che cosa ne fa il motore.

:::paragraphs{style="signature"}
postext.dev · github.com/drnachio/postext
:::

::::page{template="sheet"}
## Postext in una pagina

Postext compone libri da due ingressi: il Markdown, che dice che cos’è il testo, e una configurazione, che dice che aspetto ha. Cambia l’uno o l’altra e le pagine si ricompongono nel browser, in un attimo.

:::frame{slot="card" label="Scrivi"}
Markdown semplice e poche direttive: \`:::callout\` per un riquadro, \`:ref\` per una figura, \`[^id]\` per una nota, \`::::page\` per una pagina come questa. Il testo non dice mai dove va qualcosa.
:::

:::frame{slot="card" label="Progetta"}
Oltre cinquecento impostazioni nel pannello Grafica: la pagina e le colonne, i caratteri, i riquadri, le aperture, le testatine e una palette che ogni parte può ricolorare.
:::

:::frame{slot="card" label="Componi"}
Ogni paragrafo diviso come un tutto, colonne pari, figure nel primo spazio libero dopo la citazione, un libro reimpaginato finché i numeri di pagina non si fermano.
:::

:::frame{slot="card" label="Verifica"}
Il pannello Verifiche elenca ciò che il motore ha notato: una riga lasca, un font mancante, un colore troppo chiaro, un’immagine troppo grossolana per la stampa. Un clic porta alla riga.
:::

:::frame{slot="card" label="Pubblica"}
Un’impaginazione, cinque output: il canvas, l’HTML per lo schermo, un PDF per la stampa o la biblioteca, l’EPUB per gli e-reader e un pacchetto SCORM per un corso.
:::

:::frame{slot="card" label="Condividi"}
Un libro viaggia come un unico file .postext con capitoli, grafica, immagini e font. La riga di comando lo compone su un server; la Sandbox lo apre in qualsiasi browser.
:::

:::frame{slot="key" label="Tasti"}
Questo foglio è una pagina composta: un modello con un titolo, una cornice di flusso, una griglia di schede e un riquadro al piede della pagina, riempito dal Markdown dell’ultimo capitolo. Nell’editor, :chip[⌘ Z] annulla e :chip[⌘ F] cerca; :chip[Esc] chiude una finestra.
:::
::::

# Indice analitico {style="index" summary="Ogni voce che questa guida segna, con le sue pagine"}

:::index

# Quarta di copertina {style="back" toc="false" book="Postext" blurb="Postext compone il Markdown in libri, riviste e manuali, nel browser: ogni paragrafo diviso in righe come un tutto, colonne che finiscono alla stessa altezza, figure collocate dopo le parole che le richiamano, un PDF pronto per la stampa e un EPUB per gli e-reader. Ogni pagina di questa guida è stata composta da Postext stesso." licence="Open source · licenza MIT"}
`;
