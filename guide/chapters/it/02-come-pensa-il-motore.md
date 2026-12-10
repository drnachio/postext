# Come pensa il motore {#engine lead="Entrano testo in Markdown e una configurazione grafica; esce un albero virtuale in cui ogni lettera, figura e filetto ha coordinate esatte in millimetri. Nel mezzo, una pipeline veloce che misura senza toccare il DOM e converge in millisecondi." summary="Dagli ingressi ai quattro output: analisi, misura senza DOM, WASM e convergenza"}

Per padroneggiare davvero uno strumento conviene capire come ragiona al suo interno. Sebbene Postext risolva decisioni tipografiche complesse, la sua architettura è sorprendentemente lineare: opera come una **pipeline deterministica** priva di effetti collaterali, rappresentata nella :ref{id="pipeline-architecture"}. Se gli consegni lo stesso Markdown, la stessa configurazione e gli stessi font, produrrà esattamente le stesse pagine oggi, domani, sul tuo portatile o su un server di produzione.

Questa natura deterministica trasforma il modo di lavorare. Non esiste alcun file binario opaco che possa corrompersi né discrepanze misteriose tra l’anteprima a schermo e il file consegnato in tipografia. Tutto nasce da un’unica fonte di verità e attraversa sempre le stesse quattro fasi verificabili: analisi semantica, misura esatta, composizione e rendering.

## Separare il cosa dal come: contenuto e configurazione

La pipeline riceve tre ingredienti indipendenti che non si mescolano mai:

1. **Contenuto in Markdown arricchito.** Dichiara struttura e significato: capitoli, titoli di sezione, paragrafi, elenchi, formule, rimandi a figure, note a piè di pagina, voci dell’indice analitico, esercizi o blocchi di pagine composte. Include anche metadati YAML facoltativi nel primo capitolo (titolo, sottotitolo e autore).
2. **Configurazione grafica (`config`).** Raccoglie le regole formali del libro: formato di pagina, margini speculari, famiglie tipografiche, interlinea, stili di titolo e di riquadro, palette cromatica, testatine, modelli di pagine composte e parametri di stampa o 3D.
3. **Risorse e font.** Le immagini vettoriali o fotografiche, i modelli di tabella, i video e i file tipografici (`.woff2`, `.ttf` o `.otf`) che assicurano che il libro venga misurato con le stesse metriche esatte su qualsiasi macchina.

Separare questi tre piani significa che lo stesso manoscritto può diventare un tascabile a una colonna, un manuale accademico a colonna e mezza o una rivista a due colonne cambiando solo la configurazione, senza modificare una sola parola del testo.

:::callout{type="concept" title="Una regola irrinunciabile del progetto"}
Il testo che legge il lettore vive sempre nei capitoli o nelle risorse (didascalie ed etichette SVG); la configurazione custodisce esclusivamente forma e regole. Così correggere un refuso o tradurre il libro in un’altra lingua non costringe mai a toccare la grafica.
:::

## Passo 1: Analisi semantica del manoscritto

:index{term="parser (AST)"}Quando riceve un capitolo, il **parser** percorre il Markdown arricchito e costruisce una sequenza strutturata di blocchi: titoli con i loro attributi, paragrafi con porzioni in grassetto, corsivo o codice, contenitori delimitati (`:::callout`, `:::exercise`, `::::page`), direttive (`:::toc`, `:::index`), formule matematiche e note a piè di pagina.

Nello stesso passaggio verifica la coerenza iniziale: controlla se i rimandi `:ref{id="…"}` puntano a risorse dichiarate, estrae gli ancoraggi per i riferimenti incrociati (`{#engine}`) e associa le definizioni delle note ai loro richiami. Eventuali problemi rilevati non bloccano la composizione: vengono registrati affinché il pannello **Verifiche** ti mostri la riga esatta del file in cui intervenire.

## Passo 2: Misurare il testo senza toccare il DOM

:index{term="misura senza DOM"}Prima di decidere dove spezzare una riga o quante righe entrino in una colonna, il motore deve conoscere la larghezza reale di ogni parola. In un browser, l’approccio ingenuo consiste nell’inserire il testo in un elemento nascosto del DOM e leggerne le dimensioni. Quel metodo costringe il browser a ricalcolare stili e geometria (*reflow*) in continuazione, bloccando l’interfaccia per centinaia di millisecondi.

Postext evita completamente il DOM, come illustra la :ref{id="measurement-speed"}. Al suo posto interroga le metriche dei glifi direttamente su un leggero contesto canvas — nel browser oppure tramite una libreria canvas in Node e nella CLI — e memorizza in cache la larghezza di ogni parola, sillaba e spazio per ciascuna combinazione di font, peso e corpo.

Misurare con pura aritmetica su metriche in cache risulta tra **300 e 600 volte più veloce** che interrogare il DOM. Garantisce inoltre che i font siano caricati prima di cominciare: se una famiglia di Google Fonts o un file `.woff2` è ancora in scaricamento, il motore attende o ripete la misura appena arriva, evitando spostamenti ingannevoli all’ultimo istante.

## Passo 3: Divisione in righe in WebAssembly

:index{term="WebAssembly (WASM)"}L’operazione più intensa del motore è il **divisore ottimale di righe** (l’algoritmo di Knuth–Plass che approfondiremo nel capitolo 4). Sebbene esista un’implementazione identica in TypeScript come ripiego immediato, il nucleo gira tramite un modulo **WebAssembly compilato da Rust** di appena trenta kilobyte.

Il modulo WebAssembly si compila in background senza bloccare il primo disegno e accelera la divisione dei paragrafi da due a tre volte, producendo esattamente gli stessi a capo carattere per carattere. Ogni riga generata viene salvata in una cache indicizzata per testo, font, giustezza e opzioni tipografiche, così modificare un paragrafo ricalcola solo quel paragrafo e mai l’intero capitolo.

:::callout{type="figures" title="Il motore in cifre" placement="top"}
:::columns{count=3 breaks="2,4"}
**300–600× più veloce**
Misurare con metriche canvas e aritmetica elimina i *reflow* del DOM e permette di comporre interi capitoli tra un tasto e l’altro.

**7 passaggi in ciclo**
Struttura, misura, divisione in righe, colonne, flottanti, bilanciamento e ritmo verticale convergono entro un massimo di 5 giri.

**30 KB in WebAssembly**
Il divisore Knuth–Plass scritto in Rust gira a velocità nativa e restituisce risultati identici bit per bit su ogni piattaforma.

**4 output da 1 albero**
Canvas, HTML, PDF/X ed EPUB 3 leggono esattamente le stesse coordinate dell’Albero Virtuale del Documento (VDT).

**Modifica incrementale**
Una variazione in un paragrafo reimpagina solo il suo capitolo e aggiorna i numeri successivi senza ricostruire tutto il libro.

**100 % deterministico**
Nessuno stato nascosto né dipendenza dalla finestra: a parità di ingressi produce sempre pagine identiche.
:::
:::

## Passo 4: Sette passaggi e un ciclo di convergenza

:index{term="ciclo di convergenza"}Una volta misurate le parole, l’impaginazione vera e propria si svolge in **sette passaggi concatenati**:

1. **Strutturazione del contenuto:** raggruppa titoli, paragrafi, contenitori e rimandi nella sequenza logica del capitolo.
2. **Misura e divisione:** scompone ogni paragrafo in righe ottimali adattate alla larghezza esatta della colonna o della cornice.
3. **Assegnazione a colonne e pagine:** distribuisce i blocchi tra pagine e colonne rispettando margini, aperture e parità.
4. **Posizionamento dei flottanti:** colloca ogni figura, tabella, video o riquadro flottante nel primo spazio libero successivo alla citazione.
5. **Risoluzione dei vincoli:** impedisce titoli isolati al piede, elimina orfane e vedove e ancora le note al piede della loro colonna.
6. **Bilanciamento delle colonne:** pareggia le altezze delle colonne affiancate tramite elasticità controllate su spazi e titoli.
7. **Ritmo verticale:** riporta il blocco seguente in registro sulla griglia della linea di base condivisa.

Questi passaggi interagiscono tra loro: salvare un titolo orfano può spingere una figura alla pagina successiva, e quella figura può alterare l’equilibrio di due colonne. Per questo Postext racchiude i passaggi nel **ciclo di convergenza** mostrato nella :ref{id="convergence-loop"}: posiziona, verifica i conflitti, applica la correzione di costo minimo e ripete finché nulla cambia più — fino a un massimo di cinque iterazioni, conservando sempre la soluzione con penalità minore.

## Che cosa succede a ogni pressione di tasto

:index{term="Web Worker"}Quando scrivi nella Sandbox, il motore non getta via l’intero libro. Rianalizza e rimisura soltanto il paragrafo che stai modificando, reimpagina il capitolo corrente dentro un *Web Worker* per mantenere l’interfaccia fluida a 60 fotogrammi al secondo e aggiorna numeri di pagina, testatine e indici dei capitoli successivi solo se cambia il numero totale di pagine del capitolo modificato.

:index{term="modifica incrementale"}Se premi un altro tasto prima che il calcolo precedente termini, il worker annulla la passata superata in modo cooperativo e serve subito lo stato più recente. Inoltre, nei capitoli lunghi il worker conserva nastri di misura per paragrafo (`tapesKey`) e riutilizza intatti i riferimenti agli oggetti delle pagine invariate. Così anche un manuale illustrato di decine di pagine risponde con l’agilità di un editor di testo semplice e senza alcuno sfarfallio nell’anteprima.

## L’Albero Virtuale del Documento (VDT)

:index{term="mappa sorgente"}Il risultato finale della pipeline è l’**Albero Virtuale del Documento** (:index{term="VDT (albero virtuale del documento)"}VDT): una struttura immutabile di pagine, colonne, blocchi, righe, glifi misurati, figure, tabelle, fregi e coordinate reali espresse in millimetri e punti. Ogni riga conserva inoltre una mappa sorgente che punta al carattere esatto del Markdown da cui deriva; grazie a questa mappa, un clic su qualsiasi parola nell’anteprima porta il cursore dell’editor esattamente in quel punto.

Il VDT non sa nulla di HTML, Canvas o PDF. Questa indipendenza è ciò che garantisce che tutti i renderer — dall’anteprima del browser al generatore PDF/X per la stampa fino al libro 3D di Folio — disegnino esattamente lo stesso libro, senza scarti né sorprese in esportazione. Trattandosi di un oggetto piatto e serializzabile, può anche essere ispezionato nei test automatici, salvato in cache o confrontato pagina per pagina tra revisioni Git per individuare regressioni visive.

:::callout{type="syntax" title="Invocare il motore da codice"}
In qualsiasi applicazione JavaScript o TypeScript bastano quattro righe per comporre un libro e generare un PDF identico a quello della Sandbox:

```js {title="componi.js"}
import { buildDocument } from 'postext';
import { renderPdf } from 'postext-pdf';

const vdt = await buildDocument(
  markdown,
  config,
);
const pdf = await renderPdf(vdt, config);
```
:::

## Ispezionare e verificare la composizione

:index{term="debug (check --json)"}Uno dei grandi vantaggi di disporre di un albero virtuale esplicito è poter **ispezionare ogni decisione presa dal motore**. Eseguendo `postext check --json` oppure aprendo il pannello **Verifiche** della Sandbox, Postext segnala con precisione di pagina e riga se una figura si è spostata, se un blocco di codice ha superato il proprio riquadro, se manca un glifo o se due cornici si sovrappongono.

Il VDT conserva inoltre le metriche di convergenza (`converged: true`), i costi tipografici e gli intervalli sorgente nel Markdown, consentendo di inserire test automatici di impaginazione nel repository prima di pubblicare e bloccare ogni compilazione con sbordi o riferimenti rotti.

:::callout{type="try"}
Apri il pannello **Verifiche** nella Sandbox e prova a rompere un rimando `:ref{id="…"}` in questo capitolo: il motore individuerà l’errore all’istante e ti riporterà alla riga esatta con un clic.
:::

Questa trasparenza distingue Postext da una scatola nera: ogni avviso porta il suo numero di pagina, la sua categoria e l’offset esatto nel Markdown, permettendo di automatizzare controlli di impaginazione in integrazione continua esattamente come i test unitari del codice. Se una modifica testuale o una traduzione sposta una tabella, lascia una riga troppo lasca o sbilancia un margine, il motore lo segnala prima che arrivi al lettore o in tipografia.

Compresa la pipeline — Markdown, configurazione, misura senza DOM, divisione ottimale e albero virtuale —, nel capitolo seguente imparerai il vocabolario completo per redigere capitoli puliti, espressivi e riutilizzabili in ogni formato.
