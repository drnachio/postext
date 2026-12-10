# La pagina, la griglia e le colonne {#columns lead="Se la riga è il battito di un libro, la pagina è la sua architettura. Margini generosi, una giustezza confortevole, una griglia della linea di base condivisa e colonne che terminano alla pari trasformano un documento ordinario in un’opera di presenza." summary="Geometria della doppia pagina, giustezza e interlinea, colonne, griglia e bilanciamento"}

Ancor prima di leggere la prima parola, il lettore percepisce la proporzione di una pagina aperta. Un margine interno troppo stretto costringe a forzare il dorso per leggere le righe vicine al centro; un margine esterno esiguo lascia i pollici sopra il testo; colonne sbilanciate trasmettono subito un’impressione di bozza. In Postext tutta questa architettura si dichiara una sola volta con misure fisiche esatte.

:index{term="intercolonna (gutter)"}:index{term="abbondanza (bleed)"}La :ref{id="page-geometry-spread"} riunisce in un unico schema tutti gli elementi geometrici di una doppia pagina affiancata: la linea di **taglio** (*trim*), l’**abbondanza** di 3 millimetri che garantisce che le fasce colorate arrivino senza fili bianchi fino al bordo rifilato, i **margini speculari**, le **testatine vive**, l’**intercolonna** tra le colonne e la **griglia della linea di base** che tiene insieme l’intera doppia pagina con precisione millimetrica senza perdere le proporzioni.

## Geometria della pagina e formati abituali

:index{term="margini speculari"}Un libro in Postext può adottare uno qualsiasi dei formati standard dell’industria editoriale — raccolti nella :ref{id="preset-sizes"} — oppure dimensioni personalizzate in millimetri, pollici o punti. Attivando `margins.mirror: true`, i margini sinistro e destro vengono interpretati come **interno (dorso)** ed **esterno (taglio)** e si invertono automaticamente tra pagina pari (verso) e dispari (recto).

:index{term="formati di pagina"}Anche la numerazione segue la logica del libro: puoi usare numeri arabi, romani minuscoli (`i, ii, iii`) per i preliminari o azzerare la sequenza all’inizio del capitolo 1, mentre il visualizzatore distingue sempre il numero stampato sulla pagina dalla sua posizione fisica nel fascicolo. Questa separazione tra numero logico e foglio fisico evita errori quando si preparano fogli di copertina, indici analitici o inserti speciali.

## Giustezza, corpo e interlinea: il triangolo chiave

:index{term="giustezza e interlinea"}In tipografia ci sono tre numeri inseparabili: il **corpo** del carattere, l’**interlinea** (distanza tra due linee di base consecutive) e la **giustezza** (larghezza utile della colonna). Se aumenti la giustezza, l’occhio ha bisogno di più interlinea per ritrovare senza smarrirsi l’inizio della riga seguente.

Questa stessa guida utilizza una pagina da 210 × 280 millimetri con margini di 20 millimetri su entrambi i lati, lasciando una gabbia del testo di 170 millimetri. Composta a colonna singola, ogni riga supererebbe i 115 caratteri e risulterebbe faticosa. Dividendola in due colonne con un’intercolonna di 7,5 millimetri, ciascuna colonna misura 81,25 millimetri e accoglie tra 50 e 62 caratteri per riga in Lora da 9,5 punti su 15,6 punti di interlinea: proprio al centro della fascia di massima leggibilità.

:::callout{type="concept" title="La regola pratica della giustezza"}
Punta sempre a **45–75 caratteri per riga** (spazi inclusi) e a un’interlinea compresa tra **1,35 e 1,5 volte il corpo**. Se il formato è ampio (A4, rivista o 21 × 28 cm), passa a due colonne o a colonna e mezza anziché distendere le righe da bordo a bordo.
:::

## Tre strutture di colonna per ogni genere

Postext offre tre configurazioni di colonna pronte ad adattarsi a qualsiasi genere editoriale, mostrate nella :ref{id="column-structures"}:

1. **Una colonna (`single`):** ideale per romanzi, saggi, biografie e formati tascabili o 15 × 23 cm, dove la lettura lineare apprezza un blocco pulito e disteso.
2. **Due colonne (`double`):** lo standard di riviste, manuali tecnici, cataloghi e guide illustrate di grande formato; permette di combinare ritmo agile con tabelle, figure e riquadri a una o due colonne.
3. :index{term="colonna e mezza"}**Colonna e mezza (`one-and-a-half`):** una colonna principale ampia vicino al dorso e una fascia laterale stretta sul margine esterno riservata a figure, definizioni, note o icone. È il formato prediletto dai libri di testo moderni e dai manuali scientifici.

Tra le colonne puoi impostare l’ampiezza dell’intercolonna (`gutterWidth`) e, se lo stile lo richiede, tracciare un filetto verticale divisorio che si interrompe in modo pulito davanti a fasce, figure o titoli a tutta pagina.

## Titoli con gerarchia e senza tagli infelici

I titoli dai livelli `#` a `######` scandiscono la lettura e strutturano l’indice. In Postext ogni livello definisce font, corpo, peso, colore, modello di numerazione (`{1}.{2}` per la numerazione decimale o vuoto se preferisci titoli puliti come in questa guida) e l’eventuale salto pagina con parità pari o dispari.

:index{term="capilettera (dropCap)"}L’opzione `headings.keepWithNext: true` garantisce di serie che un titolo di sezione non resti mai orfano al piede di una colonna senza almeno due righe del paragrafo che introduce. Inoltre un livello 1 può avere un **capolettera automatico** (`dropCap`) sul suo primo paragrafo — esattamente come l’iniziale in Fraunces e le tre parole in maiuscoletto che aprono ogni capitolo di questo manuale — e un’apertura completa con fascia al vivo.

## La griglia della linea di base: armonia invisibile

Se guardi un buon libro in controluce, vedrai che le righe del fronte coincidono esattamente con quelle del retro, e che in una doppia pagina le righe della colonna sinistra e destra risultano perfettamente livellate. Questo effetto nasce dalla **griglia della linea di base**:index{term="griglia della linea di base"}.

In Postext il ritmo verticale deriva dall’interlinea del testo corrente (15,6 punti in questa guida). Quando un elemento di altezza diversa — un titolo in Bricolage Grotesque, un riquadro, un elenco o una formula matematica — interrompe quel passo, il motore regola lo spazio successivo della frazione esatta necessaria a riportare la riga seguente di testo corrente in registro sulla griglia, come mostra la :ref{id="baseline-and-balance"}.

## Colonne che terminano alla pari

Nulla tradisce prima un’impaginazione automatica mediocre di una pagina in cui la colonna sinistra arriva fino al margine inferiore e quella destra resta tre righe più corta. Per evitarlo, Postext esegue un **bilanciamento delle colonne su tre livelli di priorità**:index{term="bilanciamento delle colonne"}:

1. **Aria sopra i titoli:** aggiunge o assorbe fino a una riga di griglia sopra i titoli di sezione prima di toccare il testo.
2. **Spazio tra blocchi:** distribuisce con discrezione piccoli incrementi d’aria prima e dopo elenchi, riquadri o citazioni.
3. **Adattamento della densità del paragrafo:** come ultima risorsa in una pagina priva di titoli o riquadri, chiede al divisore Knuth–Plass di comporre un paragrafo una riga più lungo o più corto senza sacrificare la leggibilità.

Alla fine di un capitolo scatta l’aggiustamento complementare: invece di riempire tutta la colonna sinistra lasciando quasi vuota quella destra, il motore ripartisce in modo equilibrato le righe rimanenti tra le due colonne affinché il capitolo chiuda con eleganza e simmetria.

## Fasce a tutta pagina e controllo del bilanciamento

:index{term="fasce a tutta pagina"}Un titolo di livello 1, una figura panoramica, una tabella ampia o un riquadro scuro con le cifre chiave possono coprire l’intera larghezza della gabbia (`span: "page"`). Quando una fascia attraversa la pagina a metà altezza, Postext bilancia le colonne *sopra* la fascia prima di riprendere sotto di essa, così la lettura segue sempre un ordine naturale da sinistra a destra senza alcuna confusione visiva.

Se in un progetto cerchi un controllo rigoroso sulle regole di composizione — per esempio vietare che un elenco si spezzi tra due colonne o impedire che una figura slitti due pagine oltre — puoi impostare ogni regola in modalità `allow`, `warn` (segnala nel pannello Verifiche) o `avoid` (il motore cerca automaticamente un’alternativa valida).

:::callout{type="try"}
Apri il pannello **Grafica › Pagina e colonne** e cambia temporaneamente la struttura da *Due colonne* a *Una colonna*, oppure attiva la sovrapposizione visiva della griglia nella barra superiore del Canvas. Vedrai come ogni riga del testo corrente, anche dopo titoli e riquadri, cade agganciata sulle linee guida.
:::

## Quattro ricette collaudate di geometria editoriale

Se avvii un libro nuovo e sei indeciso su formato, margini e colonne, queste quattro combinazioni classiche offrono un punto di partenza solido e rodato in tipografia:

- **Romanzo o saggio letterario (150 × 230 mm):** una colonna distesa e riposante per la lettura prolungata, margini speculari da 22 mm all’interno e 18 mm all’esterno, corpo serif da 10,5 pt su 15 pt e rientro di prima riga di 4,5 mm.
- **Manuale tecnico o guida visiva (210 × 280 mm):** due colonne equilibrate con intercolonna da 7,5 mm, margini generosi da 20 mm sui lati e corpo da 9,5 pt su 15,6 pt di interlinea, la medesima architettura editoriale adottata da questa guida.
- **Libro di testo o manuale scientifico (190 × 260 mm):** *colonna e mezza*, con gabbia principale da 110 mm verso il dorso e una fascia laterale da 42 mm all’esterno dedicata a definizioni, icone, note brevi, richiami e figure.
- **Rapporto aziendale o relazione (A4, 210 × 297 mm):** una colonna ampia con margini da 28 mm oppure due colonne con intercolonna da 9 mm quando prevalgono tabelle comparative, indicatori visivi, grafici sintetici, allegati statistici, sintesi direzionali, note operative, quadri riepilogativi e serie di dati tecnici.

## Parità di pagina e chiusure pulite

:index{term="parità di pagina"}In un libro stampato le pagine viaggiano a coppie: **verso** (pari, sinistra) e **recto** (dispari, destra). Ogni titolo regola il proprio comportamento tramite `breakBefore.parity`:

- **`any`:** apre sulla pagina successiva senza fogli bianchi di cortesia; utile nei rapporti digitali.
- **`odd` o `even`:** impone il lato di apertura senza intercalare una pagina bianca se la pagina seguente coincide già.
- **`always-odd`:** apre ogni parte e ogni capitolo su pagina dispari lasciando sempre una pagina bianca a sinistra — la regola classica adottata da questa guida.

:::callout{type="concept" title="Progettare per doppie pagine"}
Un lettore non osserva quasi mai una pagina isolata: guarda due pagine alla volta. Attiva la vista a pagine affiancate nel Canvas e verifica sempre il peso visivo complessivo di ciascuna doppia pagina.
:::

## Esprimere la geometria nella configurazione

Dichiarare questa architettura in `config.page` richiede poche righe in millimetri reali:

```json {title="geometria.json"}
"page": {
  "width":  { "value": 210, "unit": "mm" },
  "height": { "value": 280, "unit": "mm" },
  "margins": { "mirror": true }
}
```

Combina questa base con `layout` e il bilanciamento automatico per collaudarla in **Folio 3D**.
