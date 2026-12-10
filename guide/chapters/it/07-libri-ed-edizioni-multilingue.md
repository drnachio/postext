# Architettura del libro ed edizioni multilingue {#languages lead="Un libro è molto più della somma dei suoi capitoli: richiede una copertina, un indice automatico, parti con una propria identità cromatica, testatine vive e la capacità di viaggiare in altre lingue e alfabeti senza duplicare il lavoro grafico." summary="Anatomia del libro, stili di capitolo, slot grafici, parti e livelli per lingua"}

Fin qui abbiamo curato la grana fine della composizione: righe, paragrafi, colonne, figure e note. Ma un lettore non apre file sparsi: tiene in mano un **libro** dotato di ritmo, gerarchia e memoria propria. In Postext ogni capitolo vive nel proprio file Markdown dentro la cartella del progetto, e il motore li assembla in una sequenza continua in cui numeri di pagina, testatine, contatori delle figure e indice analitico scorrono dall’inizio alla fine.

La parte superiore della :ref{id="book-anatomy-editions"} mostra i sei elementi architettonici che articolano un’opera completa: copertina, indice generale, pagine di parte, aperture di capitolo, doppie pagine di testo corrente e indice analitico. Nascono tutti da regole riutilizzabili nella configurazione, mai da pagine disegnate manualmente una per una in un programma desktop.

## Stili di titolo, stili di capitolo e slot grafici

:index{term="stili di titolo"}Non tutte le sezioni di un libro devono vestirsi allo stesso modo. Una copertina non porta testatina né numero di capitolo; un indice si compone spesso a colonna singola con colophon al piede; un’appendice tecnica può richiedere un corpo leggermente minore o tre colonne; l’indice analitico torna a due colonne non numerate. Ogni sezione chiede una voce visiva propria senza spezzare l’unità dell’opera.

Postext risolve questa varietà con due meccanismi puliti:

1. **Stili di titolo (`headingStyles`).** Aggiungendo l’attributo `{style="contents"}` o `{style="index"}` a un titolo `#`, applichi un insieme completo di regole per quella sezione: se numerarla o meno, se includerla nell’indice, se aprirla su pagina pari o dispari, se usare il capolettera (`dropCap: false`) e quale apertura o testatina adottare.
2. :index{term="stili di capitolo"}**Stili di capitolo (`chapterStyles`).** Permettono di cambiare il formato generale di un intero capitolo — per esempio passare a una colonna in una prefazione o cambiare carta in un inserto di tavole — ereditando tutto il resto dal progetto principale del libro.

Copertine, pagine di parte, aperture di capitolo e testatine vive si costruiscono tramite **slot grafici**: composizioni vettoriali dichiarative di riquadri, filetti, immagini e testi con segnaposto dinamici come `{title}`, `{chapterTitle}`, `{chapterNumber}`, `{partTitle}`, `{pageNumber}` o `{attr.lead}`. Ogni elemento si ancora alla pagina, all’abbondanza o a un riquadro vicino — come la fascia superiore di questo capitolo, che si adatta da sola se un titolo occupa due righe. Nessun testo del libro viene mai scolpito nella configurazione: i segnaposto leggono sempre dal Markdown del capitolo.

:index{term="progetti grafici riutilizzabili"}:::callout{type="concept" title="Un progetto grafico riutilizzabile per l’intera collana" placement="top"}
Puoi salvare la configurazione visiva di un libro — palette, caratteri, stili di titolo, riquadri e testatine — come **progetto grafico** autonomo e provarlo con un clic su qualsiasi altro manoscritto, oppure applicarlo da riga di comando con `--design` per uniformare un’intera collana editoriale.
:::

## Parti, palette vive e indice autogenerato

:index{term="parti e palette"}Le opere estese si articolano in sezioni tematiche grazie al contenitore `:::part`, provvisto di numero, titolo e palette dedicata (`palette="band=#8f6408"`). Questo breve blocco all’inizio del primo capitolo di ogni parte produce due effetti potenti insieme:

- **Inserisce una pagina di parte su pagina dispari:** impostando l’interruzione su `always-odd`, la pagina pari precedente resta pulita in bianco per offrire respiro visivo e il divisorio di parte apre a destra con numero romano, titolo ed elenco dei capitoli della parte.
- **Ricolora dinamicamente tutto il libro da quel punto in poi:** ogni elemento collegato al token di palette `band` — fasce di apertura, capilettera, titoli di sezione, numeri di pagina, punti elenco ed etichette di figura — adotta automaticamente il colore della parte (blu nella Parte I, oro nella II, verde ottanio nella III, vermiglio nella IV e indaco nella V) senza duplicare neppure uno stile.

:index{term="indice generale (:::toc)"}L’**indice generale** nasce nel punto in cui collochi la direttiva `:::toc`. Mostra ciascuna parte nel proprio colore, ogni capitolo con numero, titolo in Fraunces, sottotitolo tratto dall’attributo `{summary="…"}`, punti guida e numero di pagina esatto. Inoltre `toc.groups.keepTogether: true` impedisce che l’intestazione di una parte resti isolata al piede della pagina senza i suoi capitoli.

## Un solo libro, molte lingue e scritture

:index{term="edizioni multilingue"}Tradurre un libro impaginato in modo tradizionale è di solito un incubo: si clona il file grafico per ciascuna lingua e, appena qualcuno corregge un margine o modifica una tabella, occorre ripetere l’intervento dodici volte a mano.

:index{term="configurazione a livelli"}Postext elimina il problema con un **unico file `.postext` multilingue** dotato di configurazione a livelli, come riassume la parte inferiore della :ref{id="book-anatomy-editions"} e dettaglia la :ref{id="edition-layers"}:

- **`config` (livello condiviso):** custodisce geometria di pagina, palette, stili di riquadro, modelli e regole comuni a tutte le edizioni. Se regoli un margine o cambi il colore di parte, la modifica si propaga a tutte le lingue insieme.
- **Livello di edizione (`localized.<lingua>.config`):** contiene solo i campi che differiscono in quella lingua: codice lingua (`locale`), dizionario di sillabazione, font specifici se cambia l’alfabeto (greco, cirillico, arabo o CJK), direzione di scrittura e traduzioni di didascalie o etichette SVG.
- **`chapters.<lingua>`:** ogni edizione ha la propria cartella di capitoli Markdown tradotti. Le immagini prive di testo, le ancore dei fumetti e le aree sicure restano condivise una sola volta.

## Tradurre osservando la pagina reale dal vivo

Passando dall’inglese all’italiano o al tedesco, un testo tende ad allungarsi tra il 15 % e il 30 %. Poiché ogni edizione in Postext ricompone istantaneamente colonne e flottanti, chi traduce vede subito se un titolo va su tre righe, se una figura slitta o se una card di una pagina composta trabocca.

La Sandbox agevola questo lavoro offrendo nel pannello **Grafica** un selettore per alternare tra *Tutte le lingue* (modificare la base comune) e una lingua specifica (aggiungere una variazione solo per quell’edizione), e permette di creare una nuova edizione linguistica dal menu del libro senza uscire dal browser.

:::callout{type="try"}
Nel pannello **Grafica › Colori**, fai clic su *Colore di parte* oppure apri **Progetti grafici** e prova in anteprima temporanea lo stile *Romanzo* o *Rivista* su questo libro. Vedrai cambiare l’intera estetica editoriale in un secondo senza alterare una parola del testo; scartando la prova, la guida torna al suo aspetto originale.
:::

## Organizzare un libro in cartelle e capitoli

Su disco, un progetto Postext mantiene una struttura pulita pensata per il lavoro di squadra con Git:

- **Capitoli ordinati per lingua:** ogni capitolo vive nel proprio file Markdown dentro la cartella della lingua (`chapters/it/`), elencato in ordine in `preset.json`. Solo il primo file porta il blocco YAML iniziale (`title`, `subtitle`, `author`) che alimenta i segnaposto della copertina e della stampa.
- :index{term="unire libri (postext join)"}**Unire libri parziali (`postext join`):** quando più autori o traduttori lavorano in parallelo su capitoli diversi, ciascuno può consegnare un pacchetto parziale con `{startAt=N}` sul titolo di apertura; `postext join` integra i capitoli al loro posto, rinomina eventuali risorse in conflitto e preserva intatto il progetto grafico comune.
- :index{term="numerazione romana (:::numbering)"}**Numerazione flessibile (`:::numbering`):** puoi aprire i preliminari in numeri romani (`i, ii, iii`) e ripartire in cifre arabe da `1` all’inizio del primo capitolo, senza alterare l’indice fisico né i segnalibri delle pagine del PDF.

## Progettare testatine vive, numeri di pagina e piedi di apertura

:index{term="testatine vive e numeri di pagina"}Testatine e piedi di pagina non sono testi fissi copiati a mano, ma **slot grafici**:index{term="slot grafici"} filtrati per parità (`parity: "even"` / `"odd"`) e per ruolo della pagina (`pages: "body"`, `"opener"` o `"blank"`):

- **Sulle pagine di testo corrente:** la pagina pari (verso) mostra il titolo del libro a sinistra e la pagina dispari (recto) allinea il capitolo corrente (`{chapterTitle}`) a destra sopra un filetto sottile, mentre il numero di pagina compare centrato al piede nel colore di parte.
- **Sulle aperture di capitolo:** la testatina superiore scompare per lasciare respiro alla fascia di apertura, mentre il numero resta centrato al piede nella medesima posizione (`pages: "opener"`).
- **Sulle pagine bianche di cortesia:** sia testatina sia numero vengono soppressi (`pages: "blank"`), lasciando la pagina sinistra completamente pulita e silenziosa prima di ciascuna parte e ciascun capitolo.

## Font per sistema di scrittura e ripieghi aperti

:index{term="font di ripiego"}:index{term="font tipografici"}Ogni famiglia tipografica copre un insieme definito di glifi e scritture. Mentre le edizioni latine di questa guida usano Fraunces, Lora, Bricolage Grotesque e Geist, le edizioni greca e russa passano automaticamente nel loro livello `localized` a famiglie con copertura completa dei rispettivi alfabeti, e le edizioni araba, cinese e giapponese selezionano caratteri progettati appositamente per la propria scrittura e direzione di lettura. Se lavori con un carattere commerciale a licenza ristretta, puoi dichiararlo con `redistributable: false` associandogli un font aperto di ripiego (`fallback`) con metriche e larghezze equivalenti per condividere i pacchetti con redattori e traduttori senza violare alcuna licenza tipografica.

## Come aggiungere una nuova lingua a un libro esistente

Quando la prima edizione è completa e desideri avviare una traduzione, il flusso multilingue di Postext si riassume in quattro passi chiari:

1. **Crea la nuova edizione nello stesso pacchetto:** nella Sandbox scegli *Libri › Aggiungi una lingua…* (oppure crea la cartella `chapters/<lingua>/` su disco). Non clonare mai il progetto né duplicare la configurazione di base `config`, così ogni miglioria grafica futura raggiungerà subito tutte le edizioni.
2. **Traduci i capitoli e le didascalie:** traduci i file Markdown lasciando intatti gli identificativi (`{#engine}`, `:ref{id="…"}` e `slot="…"`), e inserisci in `localized.<lingua>.resources` soltanto didascalie, tabelle e testi alternativi tradotti, senza duplicare le immagini condivise.
3. **Adatta solo ciò che cambia nella scrittura:** passando a un altro alfabeto o direzione (come arabo, cinese o giapponese), imposta le famiglie tipografiche e le regole di punteggiatura dentro `localized.<lingua>.config` lasciando ereditare tutto il resto.
4. **Verifica tutte le edizioni insieme:** esegui `postext check --locale <lingua>` per ciascuna edizione e controlla nel dettaglio che nessuna traduzione introduca avvisi di glifi mancanti, contrasto insufficiente, sbordi nelle cornici, riferimenti interrotti, colonne sbilanciate o salti di pagina indesiderati prima di pubblicare.

:::callout{type="concept" title="Una modifica grafica raggiunge dodici lingue all’istante"}
Grazie alla configurazione a livelli, correggere un margine o cambiare la dimensione dei titoli di sezione in `config` aggiorna automaticamente tutte le edizioni linguistiche del libro senza rompere le particolarità di alcun alfabeto.
:::

## Come si dichiara un livello di lingua

Osserva quanto è compatta l’ereditarietà a livelli per far convivere inglese e arabo accanto all’italiano nello stesso `.postext`:

```json {title="livelli.json"}
"localized": {
  "en": { "config": { "locale": "en-us" } },
  "ar": { "config": { "locale": "ar" } }
}
```

## Provare progetti grafici alternativi senza rischi

Da **Grafica › Progetti grafici** nella Sandbox puoi visualizzare in anteprima qualunque stile salvato (*Romanzo*, *Manuale*, *Rivista*) oppure applicarlo da terminale con `--design`; se non ti convince, scarti la prova senza toccare né il testo né le traduzioni.

Questo stesso principio di separazione tra contenuto e forma ci permette di compiere un salto ulteriore nella Parte III: lasciare il testo corrente tradizionale per costruire pagine composte su modelli, fumetti con balloon, partiture musicali e quaderni di esercizi interattivi.
