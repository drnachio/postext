:::part{number="I" title="Fondamenti" palette="band=#2b4acb"}
1. Che cos’è Postext e perché esiste
2. Come pensa il motore
3. Scrivere in Markdown editoriale
:::

# Che cos’è Postext e perché esiste {#por-que lead="Per cinque secoli la stampa ha perfezionato l’arte di comporre pagine leggibili; il web, al contrario, è nato per mostrare interfacce flessibili. Postext getta un ponte tra i due mondi: trasforma il testo in Markdown in libri, riviste e manuali con rigore editoriale." summary="La differenza tra progettare un sito web e comporre un libro, e come Postext la risolve"}

Postext è un **motore di impaginazione editoriale open source** che porta il mestiere classico della tipografia professionale nel browser e nella riga di comando. La sua premessa è diretta e liberatoria: tu scrivi il contenuto in Markdown arricchito:index{term="Markdown arricchito"}, definisci l’aspetto visivo tramite un oggetto di configurazione:index{term="configurazione"} e il motore calcola la geometria esatta di ogni pagina in vere unità tipografiche — millimetri e punti — pronte per schermo e stampa.

A partire da quell’unico calcolo, Postext genera quattro output coerenti tra loro: un’anteprima interattiva su canvas, un’edizione in HTML per la lettura sul web, un PDF pronto per la stampa e un libro elettronico EPUB 3. Ciò che vedi mentre lavori sullo schermo coincide riga per riga, a capo per a capo e margine per margine con ciò che riceverà la tipografia.

Questo stesso manuale è la migliore dimostrazione. Nessuno ha trascinato a mano una figura in un angolo né digitato i numeri di pagina dell’indice. Le pagine di parte in cinque colori, i capilettera che aprono ogni capitolo, le testatine vive, i diagrammi vettoriali, la striscia a fumetti, la partitura e gli esercizi interattivi nascono tutti da un unico file aperto `.postext`.

:::callout{type="try" placement="top"}
Apri il pannello **Testo** della Sandbox, seleziona questo primo capitolo e aggiungi o cancella una frase in questo paragrafo. Osserva come la pagina si ricompone in pochi millisecondi, le colonne tornano ad allinearsi al piede e tutti i numeri dell’indice si aggiornano senza che tu debba intervenire.
:::

Se preferisci una panoramica rapida, il :ref{id="postext-showreel"} riassume in due minuti come lavora il motore: in Folio 3D si avvia sulla pagina, su carta lo apre il codice QR.

Tutto ciò che vedrai lungo queste pagine — da un semplice romanzo a manuali tecnici, riviste, fumetti o corsi interattivi — risponde sempre alla stessa disciplina: testo pulito da un lato, regole tipografiche dichiarative dall’altro.

## Due mestieri diversi: progettare interfacce e comporre pagine

:index{term="CSS e impaginazione editoriale"}Il CSS moderno è straordinario per costruire applicazioni web. Flexbox, Grid e le container query permettono di creare pannelli, moduli e layout che si adattano con fluidità a qualsiasi schermo. Tuttavia, progettare un’applicazione e comporre un libro sono problemi di natura diversa, come mostra visivamente la :ref{id="web-vs-editorial"}.

In un’interfaccia web comanda la finestra: il lettore scorre il contenuto senza un inizio o una fine fissi e ogni componente reagisce in modo locale al proprio contenitore. In una pubblicazione editoriale, al contrario, **la pagina ha limiti fisici**. Ogni foglio possiede un formato chiuso, margini che rispettano il dorso e il taglio, e una sequenza di colonne dove testo, immagini e note devono convivere senza sovrapporsi.

:::callout{type="concept" title="La regola d’oro dell’impaginazione editoriale"}
In un libro nessuna decisione è locale. Spostare una figura di tre righe verso il basso altera l’equilibrio della colonna, sposta una nota a piè di pagina, cambia il salto di pagina e aggiorna l’indice analitico venti fogli più indietro.
:::

Quando proviamo a impaginare libri, manuali o rapporti estesi usando solo il CSS, incontriamo limiti strutturali che la :ref{id="feature-comparison"} sintetizza punto per punto:

1. **Colonne bilanciate che conoscono il proprio contenuto.** La ripartizione in colonne del CSS distribuisce le righe senza sapere se c’è un titolo isolato, una figura flottante in attesa di spazio o un margine superiore che si potrebbe assorbire per far terminare entrambe le colonne alla pari.
2. **Divisione in righe sull’intero paragrafo.** Il browser va a capo in modo greedy: riempie la prima riga e passa alla successiva senza voltarsi indietro. Un tipografo valuta l’intero paragrafo per distribuire gli spazi in modo uniforme ed evitare canali bianchi.
3. **Controllo reale di orfane, vedove e righe corte.** Lasciare isolata la prima o l’ultima riga di un paragrafo a un cambio di colonna spezza la lettura, e lasciare una breve parola sola sull’ultima riga (una *riga corta* o *runt*) guasta la chiusura del paragrafo.
4. **Griglia della linea di base condivisa.** In ogni pubblicazione ben curata, le righe della colonna sinistra e destra poggiano esattamente alla stessa altezza, così le pagine si fronteggiano in armonia attraverso l’intercolonna e in trasparenza sul foglio.
5. **Apparato editoriale completo.** Testatine vive che cambiano a ogni capitolo, numeri di pagina romani o arabi, capitoli che aprono sempre su pagina pari o dispari, note ancorate alla colonna che le richiama e indici automatici con numeri esatti. Così, anche aggiungendo un intero capitolo all’inizio del libro, tutta la struttura di numeri, testatine e indici si riallinea all’istante senza dover reimpaginare a mano.

:::callout{type="quote" placement="top"}
_L’impaginazione editoriale è un problema di equilibrio globale. Al browser è stato dato un linguaggio eccellente per descrivere scatole, ma mai il motore per bilanciare un libro intero._
:::

## Che cosa risolve rispetto agli strumenti classici

:index{term="InDesign (.idml)"}È naturale chiedersi perché non usare semplicemente un programma di videoscrittura, Adobe InDesign o LaTeX. Ognuno di questi strumenti svolge bene il proprio compito, ma è nato in un’epoca diversa e con presupposti estranei al web moderno, come mette a confronto la :ref{id="tools-comparison"}.

- **I programmi di videoscrittura** permettono di redigere con facilità, ma offrono un controllo tipografico limitato e qualsiasi variazione di lunghezza di un capitolo scompagina figure, tabelle e interruzioni senza un criterio stabile.
- **Adobe InDesign** resta lo standard degli studi di grafica editoriale, ma richiede lavoro manuale pagina per pagina, dipende da file proprietari da scrivania e non può essere incorporato in un’applicazione web né automatizzato con semplicità in una pipeline di codice.
- **LaTeX** offre una composizione matematica e accademica ammirevole, ma la sua sintassi è ostica per gli autori non tecnici, il suo ambiente di compilazione vive fuori dal browser e i suoi modelli visivi sono difficili da personalizzare e condividere in squadra.

Postext unisce il meglio di entrambi i mondi: eredita le regole editoriali che hanno reso grandi TeX e l’editoria professionale, ma lo fa come una **libreria leggera in JavaScript e WebAssembly** che gira nel browser, in Node, in Bun o da un unico eseguibile da riga di comando.

## Cinque secoli di mestiere dentro un motore moderno

Le regole applicate da Postext non sono capricci tecnici: condensano secoli di esperienza di lettura. Sappiamo che l’occhio umano legge con maggiore comodità righe tra 45 e 75 caratteri — per questo questo manuale usa due colonne invece di righe che attraversano tutti i 170 millimetri della gabbia. Sappiamo anche che il testo giustificato richiede una tessitura grigia uniforme, senza fenditure verticali, e che un’illustrazione deve apparire sempre *dopo* la frase che la cita, mai prima.

Per generazioni i compositori hanno applicato queste regole a mano in officina. Nel 1978 Donald Knuth ha tradotto in software la divisione ottimale dei paragrafi con TeX. Postext raccoglie quel testimone ed estende l’automazione all’intero libro: dalle citazioni e tabelle divise tra pagine fino ai fumetti, alle partiture musicali, agli esercizi didattici e alla prestampa professionale in PDF/X.

## Come sfruttare questa guida e a chi si rivolge

Questa guida è articolata in **cinque parti progressive** per consentirti di procedere al tuo ritmo:

- **Parte I · Fondamenti** spiega perché esiste Postext, come funziona la sua pipeline interna e come scrivere contenuti con il suo Markdown arricchito. Al termine del capitolo 3 saprai già redigere documenti completi.
- **Parte II · Il mestiere tipografico** percorre la composizione dal piccolo al grande: riga e paragrafo, griglia e colonne, figure e riquadri, fino all’architettura dei libri multilingue.
- **Parte III · Oltre il testo corrente** mostra con esempi vivi le pagine composte tramite modelli, i fumetti impaginati dal motore, le partiture musicali e gli esercizi correggibili.
- **Parte IV · Dallo schermo alla tipografia** copre la Sandbox interattiva, gli output digitali, la prestampa professionale, la vista 3D Folio e l’automazione con CLI, Word, InDesign e agenti IA.
- **Parte V · Integrazione e sviluppo** guida i team di ingegneria nell’incorporazione di `postext-viewer`, nelle interrogazioni geometriche UTF-16, nella conservazione di ancore e marcature dopo le revisioni, nella modifica in pagina e nel rilascio su Node e in produzione.

Se lavori in una **casa editrice**, potrai mantenere un unico originale per stampa, web ed EPUB senza duplicare mai il lavoro redazionale né riallineare impaginazioni separate. Se realizzi **corsi o documentazione tecnica**, avrai formule, codice, tabelle ed esercizi senza lottare con la paginazione. Se sei uno **sviluppatore**, integrerai una composizione professionale in poche righe di codice. E se sei un **grafico**, descriverai lo stile una volta sola per vederlo rispettato con coerenza su centinaia di pagine.

:::callout{type="note" title="Che cosa Postext non pretende di essere"}
Postext non sostituisce il CSS per costruire interfacce né pretende di essere una tela di disegno libero dove trascinare a mano ogni singolo riquadro o ritoccare le pagine una per una. La sua forza sta nel separare con rigore il **contenuto** (che vive nel Markdown del manoscritto) dalla **forma** (che vive nella configurazione dichiarativa), così che ogni modifica di testo o di stile si propaghi con coerenza, rapidità e senza sforzo lungo tutte le pagine del libro.
:::

## Che cosa serve per iniziare oggi stesso

Non occorre installare alcun software pesante né configurare un ambiente di compilazione per creare il tuo primo libro. Hai subito due punti di accesso in base al tuo modo di lavorare:

- **Nel browser:** apri **postext.dev**, entra nella Sandbox e inizia a modificare questa stessa guida oppure crea un libro vuoto dal pannello **Libri**. Tutto viene salvato localmente sul tuo computer e puoi esportare PDF, EPUB o `.postext` senza registrazione.
- **Dal terminale:** installa il binario autonomo `postext` (o usa `npx postext-cli`) per compilare cartelle Markdown in meno di un secondo, osservare modifiche con `--watch` o generare libri da Git.

Inoltre, ogni progetto nato nel browser si scarica come `.postext`, si versiona in Git nel tuo editor e torna nella Sandbox quando vuoi rifinire la grafica.

## Che cosa saprai padroneggiare alla fine del libro

Chiudendo l’ultima pagina saprai redigere manoscritti in Markdown arricchito, scegliere una geometria equilibrata, gestire flottanti, tabelle, pagine composte, fumetti ed esercizi, e preparare file per HTML, EPUB 3 e stampa PDF/X.

Se poi integri Postext in un’app web o su un server, padroneggerai il visualizzatore, i profili UTF-16, le ancore resistenti alle revisioni, la modifica diretta e i requisiti di produzione. Nel capitolo seguente apriamo il cofano del motore per seguire passo dopo passo la sua pipeline deterministica.
