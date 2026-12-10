:::part{number="II" title="Il mestiere tipografico" palette="band=#8f6408"}
4. L’arte della riga e del paragrafo
5. La pagina, la griglia e le colonne
6. Figure, tabelle, riquadri e note
7. Architettura del libro ed edizioni multilingue
:::

# L’arte della riga e del paragrafo {#tipografia lead="Un paragrafo di qualità editoriale non si spezza mai riga per riga. Postext valuta l’intero blocco in una volta, pesa il ritmo della spaziatura, i trattini e le parole isolate, e sceglie la combinazione che offre la tessitura più riposante per l’occhio." summary="Algoritmo Knuth–Plass, sillabazione, scritture del mondo, vedove, elenchi e matematica"}

:index{term="grigio tipografico"}La differenza tra una pagina che invita a leggere per ore e una che stanca già al terzo paragrafo si nasconde spesso in una qualità visiva che quasi nessuno nomina consapevolmente: il **grigio tipografico**. Se socchiudi gli occhi davanti a un buon libro stampato, ogni colonna presenta una macchia grigia uniforme e riposante, senza fenditure bianche che serpeggiano verso il basso né righe soffocate accanto ad altre troppo larghe.

I browser e molti programmi di videoscrittura non ottengono questa uniformità perché adottano un algoritmo **greedy**: riempiono la prima riga con quante più parole ci stanno, allargano gli spazi di quella sola riga e passano alla successiva senza guardarsi mai indietro. Quando arriva una parola lunga all’inizio della seconda riga, la prima si stira di colpo e compare un vuoto fastidioso.

## Come decide Postext dove andare a capo: Knuth–Plass

Per evitare questi strappi bruschi, Postext implementa l’algoritmo di **Donald Knuth e Michael Plass**:index{term="Knuth–Plass, algoritmo di"} (lo stesso che rende leggendaria la composizione di TeX). Invece di decidere una riga isolata, il motore modella l’intero paragrafo come una catena di tre elementi fondamentali, illustrati nella :ref{id="knuth-plass-comparison"}:

- :index{term="scatole, colla e penalità"}**Scatole:** parole, sillabe o formule di larghezza fissa che non possono restringersi.
- **Colla:** spazi tra le parole con una larghezza naturale e un’elasticità calibrata per allungarsi o comprimersi con dolcezza secondo la densità di ciascuna frase, evitando canali bianchi o righe troppo serrate.
- **Penalità:** possibili punti di a capo — come una sillaba con trattino — a cui viene assegnato un costo numerico in base a quanto sono desiderabili.

Con questa mappa il motore calcola quanta deformazione subisce ogni riga candidata, classifica la sua tensione in quattro gradi (*stretta*, *normale*, *lasca* e *molto lasca*) e aggiunge una penalità extra se due trattini cadono su righe consecutive o se una riga molto lasca tocca direttamente una molto stretta. Il costo globale viene calcolato per programmazione dinamica in microsecondi, scegliendo il percorso di demerito minimo per l’intero paragrafo:

$$d = (1 + b + p)^2$$

A volte sacrificare un millimetro sulla prima riga permette alle quattro successive di respirare con naturalezza ed evita un canale bianco al centro della colonna. Questa visione d’insieme è impossibile riga per riga e spiega perché un paragrafo composto da Postext assomigli subito a quello di un libro stampato a regola d’arte.

:::callout{type="concept" title="Giustificato o a bandiera: entrambi si ottimizzano"}
Sebbene associamo di solito Knuth–Plass al testo giustificato, Postext lo applica anche al testo allineato a sinistra (*a bandiera*). Invece di lasciare righe lunghissime seguite da altre cortissime, il motore equilibra il profilo destro del paragrafo affinché la sagoma risulti armoniosa e agevole da seguire.
:::

## Sillabazione e dizionari linguistici

In colonne strette da 75 a 85 millimetri, giustificare senza dividere le parole genera vuoti inevitabili. Postext include i pattern di **sillabazione**:index{term="sillabazione"} di Liang in nove lingue pronte all’uso: italiano, spagnolo, catalano, inglese, francese, tedesco, portoghese, olandese e greco, oltre al supporto per il russo.

Ogni lingua applica le proprie regole ortotipografiche: quanti caratteri minimi devono restare prima e dopo il trattino (per esempio `leftmin` e `rightmin`), se le parole in maiuscolo o quelle brevi possono essere divise e quale penalità pesa su ciascun trattino rispetto alla spaziatura. Puoi persino indicare eccezioni specifiche in un dizionario proprio del libro — utile per marchi, toponimi o termini medici — oppure marcare un breve passo in un’altra lingua con `:lang[…]{lang="en"}` perché si divida secondo le regole di quella lingua senza cambiare il resto del capitolo.

## Orfane, vedove, righe corte e norme redazionali

Oltre alla spaziatura interna esistono piccoli difetti di fine paragrafo e di salto colonna che rivelano un’impaginazione trascurata e affaticano lo sguardo. La :ref{id="widow-orphan-runt"} raccoglie i tre classici che Postext previene automaticamente a ogni cambio di colonna:

- :index{term="orfane e vedove"}**Riga orfana:** la prima riga di un paragrafo rimasta abbandonata al piede di una colonna mentre il resto del paragrafo passa alla successiva.
- **Riga vedova:** l’ultima riga di un paragrafo che cade isolata in testa a una nuova colonna.
- :index{term="riga corta (runt)"}**Riga corta (*runt*):** una sola breve parola — o un residuo di meno di venti caratteri — rimasta appesa alla fine di un paragrafo. Quando accade, il motore rivaluta l’intero paragrafo per vedere se raccogliendo leggermente gli spazi assorbe quella parola oppure se conviene portare giù una compagna dalla riga precedente senza alterare il grigio tipografico.

A questi controlli si affiancano le cosiddette *norme redazionali* della tradizione editoriale: **scale di trattini** (evitare più di due o tre righe consecutive chiuse da un trattino), **ripetizioni** (parole identiche impilate all’inizio o alla fine di righe vicine) e **ampiezza minima dell’ultima riga** (evitare righe finali esageratamente corte). Ogni regola può essere impostata su *consenti*, *avvisa in Verifiche* oppure *evita attivamente*.

## Scritture del mondo: cinese, giapponese e arabo

La tipografia professionale non finisce con l’alfabeto latino. Postext tratta **cinese**, **giapponese** e **arabo** come cittadini di prima classe, applicando le norme native di ciascuna tradizione quando cambi `config.locale`:

- :index{term="furigana (ruby)"}:index{term="cinese e giapponese (CJK)"}**Cinese e giapponese (CJK):** in queste scritture ogni ideogramma occupa un quadrato uniforme (*em*), non esistono spazi tra parole né sillabazione con trattini, e la punteggiatura segue regole rigorose di inizio e fine riga (*kinsoku*), come mostra la :ref{id="cjk-composition"}. La variante regionale (`zh-Hans-CN`, `zh-Hant-TW`, `ja-JP`) regola automaticamente la compressione dei segni contigui (come lo stile *Kaiming*), la punteggiatura sporgente a fine riga (*burasagari*), le glosse *furigana* (`{kanji|lettura}`) e i punti di enfasi (*boten*). Con `writingMode: "vertical-rl"`, l’intero libro ruota in composizione verticale da destra a sinistra e si rilega sul margine destro.
- :index{term="kashida (arabo)"}:index{term="arabo (destra-sinistra)"}**Arabo e scritture da destra a sinistra:** impostando la lingua araba (`locale: "ar"`), il motore inverte automaticamente il flusso di lettura, l’ordine delle colonne, i margini interni e la rilegatura. Poiché le lettere arabe si legano tra loro, non vengono mai spezzate con trattini né spaziate tra caratteri; al loro posto il motore applica la giustificazione con estensione calligrafica (*kashida*), conserva i segni vocalici (*harakat*), sostituisce il corsivo con il grassetto e rispetta i blocchi latini incorporati secondo l’algoritmo bidirezionale di Unicode.

## Enfasi, cifre, elenchi e matematica vettoriale

I dettagli microtipografici completano la qualità di una riga:

- **Famiglie autentiche e cifre:** corsivo e grassetto impiegano sempre tagli autentici della famiglia, mai inclinazioni artificiali. Puoi scegliere cifre *elzeviriane* (minuscole, ideali nella narrativa) o *tabellari* (allineate in verticale, indispensabili in colonne di prezzi o rapporti).
- **Elenchi numerati e puntati:** supportano fino a cinque livelli con punto elenco, numerazione araba, romana o alfabetica, rientro sporgente allineato alla griglia e colore legato alla palette del libro.
- :index{term="matematica (MathJax)"}**Matematica di qualità accademica:** le formule scritte in sintassi LaTeX — come $e^{i\pi} + 1 = 0$ dentro una frase — sono composte con **MathJax come tracciati vettoriali puri** in Canvas, HTML, PDF ed EPUB. Le equazioni in display poggiano sulla griglia della linea di base, supportano matrici, frazioni complesse e definizioni per casi, e conservano il testo accessibile:

$$\sum_{n=1}^{\infty} \frac{1}{n^2} = \frac{\pi^2}{6} \qquad f(x) = \begin{cases} x^2 & \text{se } x \ge 0 \\ -x & \text{se } x < 0 \end{cases}$$

:::callout{type="try"}
Apri **Grafica › Tipografia** nella Sandbox e prova a disattivare temporaneamente *Divisione ottimale in righe* ed *Evita righe corte*. Osserva come cambiano subito il ritmo degli spazi e le chiusure dei paragrafi in questa stessa pagina; poi riattivali per apprezzare il contrasto nelle due colonne affiancate e notare come scompaiono i vuoti irregolari.
:::

## Poesia, tabulatori e rientri con criterio

Non tutti i testi si compongono come prosa continua. Postext offre strumenti tipografici mirati per generi che richiedono allineamenti intenzionali senza ricorrere mai a file di spazi:

- :index{term="poesia e verso"}**Verso e poesia (`:::verse`):** conserva esattamente ogni a capo del verso, i rientri iniziali dell’originale e le pause tra strofe. Con `keepStanzas: true` evita di spezzare strofe brevi (come haiku o quartine) tra due pagine, e nella poesia araba classica allinea automaticamente i due emistichi separati da `||`.
- :index{term="tabulatori (:tab)"}**Tabulatori reali (`:tab`):** menu, elenchi di personaggi, listini, tabelle di punteggio o moduli si risolvono con fermate di tabulazione nello stile di paragrafo (`tabStops`), con allineamento a sinistra, a destra, centrato o decimale e linee guida puntinate o filetti sottili. Nel PDF taggato i punti guida sono marcati come artefatti affinché lo screen reader legga direttamente «Capitolo 4, pagina 20».
- :index{term="numeri di riga"}**Numeri di riga al margine (`lineNumbers`):** in edizioni critiche, opere classiche, testi giuridici o antologie poetiche, il motore numera automaticamente ogni cinque righe sul margine esterno senza scrivere alcun numero nel testo.

## Microtipografia: impostazioni consigliate per iniziare

Quando progetti da zero una nuova pubblicazione in italiano, questi cinque parametri di `bodyText` assicurano un risultato editoriale solido fin dalla prima bozza:

1. **Attiva divisione ottimale e sillabazione:** abilitare il taglio sull’intero blocco (`optimalLineBreaking`) insieme alla sillabazione italiana (`hyphenation` in `it`) elimina quasi tutte le righe lasche e i canali bianchi.
2. **Scegli rientro o spaziatura, mai entrambi insieme:** in libri e manuali un rientro di prima riga di 4 mm (`firstLineIndent`) senza spazio extra tra paragrafi preserva la continuità del ritmo verticale.
3. **Attiva le protezioni di chiusura del paragrafo:** le opzioni `avoidWidows`, `avoidOrphans` e `avoidRunts` collaborano nel ciclo di convergenza senza richiedere interventi manuali.
4. **Collega i colori dell’enfasi alla palette:** lascia `boldColor` e `italicColor` sull’inchiostro principale (`ink`) e riserva il colore di parte (`band`) ai titoli di sezione, ai rimandi `:ref` e agli elementi di navigazione, evitando pagine sovraccariche.
5. **Controlla la tessitura a doppia pagina:** riduci lo zoom del Canvas al 50 % per osservare il *grigio tipografico* complessivo senza distrarti con le singole parole. Un buon paragrafo si riconosce subito dall’uniformità dei margini e dall’assenza di canali verticali.

:::callout{type="concept" title="La buona tipografia non grida"}
Il miglior complimento a una scelta tipografica è che nessuno la noti: il lettore avanza pagina dopo pagina senza ostacoli visivi, mentre il motore veglia in silenzio su ogni spazio, trattino e chiusura di paragrafo.
:::

Padroneggiata l’architettura interna della riga e del paragrafo, il passo naturale è costruire il contenitore che li ospita: la pagina, i suoi margini speculari, la griglia della linea di base condivisa e il bilanciamento automatico tra colonne affiancate, tutti temi che affrontiamo in dettaglio nel capitolo successivo per progettare doppie pagine armoniose.
