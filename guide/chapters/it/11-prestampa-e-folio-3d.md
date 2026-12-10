# Prestampa, finiture e il libro in 3D {#press lead="Una tipografia pone domande molto diverse da quelle di uno schermo: se le immagini hanno risoluzione sufficiente, se il nero del testo stampa su una sola lastra, se ci sono inchiostri metallizzati o fustelle e quanto misura il dorso reale. Postext risolve tutto e ti fa tenere in mano il libro in 3D prima di stampare un solo foglio." summary="Verifiche, contrasto, colore CMYK/ICC, tinte piatte, fustelle, copertina, PDF/X e Folio 3D"}

:index{term="tinte piatte (PANTONE)"}Tra un file gradevole sul monitor e una segnatura pronta per andare in macchina intercorrono dettagli tecnici decisivi. Un testo nero composto in quadricromia (CMYK) genera aloni sfocati al minimo fuori registro; una fotografia a 90 dpi appare accettabile a schermo ma impastata su carta patinata; una fascia priva di abbondanza lascia un fastidioso filo bianco quando la taglierina rifila il volume. Postext integra tutti i controlli e gli strumenti della **prestampa professionale** direttamente nel motore e nella Sandbox.

In questo capitolo percorriamo quell’ultimo tratto verso la tipografia: dai controlli automatici di integrità e contrasto alla conversione colore con profili ICC, dalle tinte piatte metallizzate alle fustelle, dal calcolo automatico del dorso fino all’ispezione fisica dell’esemplare in Folio 3D.

## Verifiche continue, contrasto e preflight

:index{term="Verifiche e preflight"}Mentre lavori, il pannello **Verifiche** (e il comando `postext check` da terminale) analizza l’intero libro in background raggruppando tre famiglie di controlli:

- **Integrità e impaginazione:** individua rimandi `:ref` rotti, font privi di qualche carattere usato nel testo, sbordi nelle cornici delle pagine composte, salti di livello nei titoli, righe eccessivamente lasche e testo editoriale finito per errore nella configurazione.
- :index{term="contrasto WCAG"}**Accessibilità e contrasto WCAG:** calcola il rapporto di contrasto di ogni coppia testo-sfondo — in corpo, titoli di sezione, riquadri, tabelle e codice —, distingue la soglia minima AA dal livello AAA per testi piccoli e avvisa se un tratto sottile su sfondo colorato compromette la leggibilità.
- **Preflight tipografico:** prima di esportare il PDF finale controlla che tutte le fotografie raggiungano la risoluzione minima alla dimensione di stampa (300 dpi predefiniti; avviso sotto 150 dpi), che nessuna immagine resti in RGB non convertito quando la destinazione è CMYK, che le fasce al vivo sporgano almeno 3 millimetri oltre il taglio e che non esistano filetti capillari troppo sottili per la lastra.

## Colore CMYK, tinte piatte e finiture speciali

:index{term="nero puro (K100)"}:index{term="PDF!PDF/X-1a e PDF/X-4"}:index{term="colore CMYK e profili ICC"}I colori progettati a schermo sono descritti in RGB, ma una tipografia offset o digitale stampa con inchiostri fisici. Postext converte il libro mediante **profili ICC reali** (come *FOGRA39* in Europa o *SWOP* in Nord America), gestisce il **nero puro (`K = 100 %`)** con sovrastampa controllata sul testo corrente per evitare aloni e genera PDF conformi agli standard **PDF/X-1a** e **PDF/X-4** pronti per la consegna diretta in stampa.

Oltre alla quadricromia, la palette supporta **tinte piatte** (*spot ink*, come i cataloghi Pantone) e **finiture speciali**:

- **Inchiostri metallizzati e stampa a caldo (*foil*):** in questa stessa guida il colore oro (`#d8a21b`) è dichiarato come `PANTONE 871 C` con finitura metallizzata. A schermo appare come un giallo ocra pulito; nel PDF/X viaggia sulla propria lastra `Separation`, e nella vista Folio 3D brilla come oro vero inclinando il libro sotto la luce.
- :index{term="vernice selettiva"}**Vernice selettiva (lucida, satinata o opaca), bianco coprente su carte scure e inchiostri fluorescenti:** si dichiarano nella palette o in copertina e si ispezionano lastra per lastra nell’anteprima delle separazioni della Sandbox, compresa la stampa economica a **due colori** (nero più un unico colore aziendale).

## Fustelle e foglio completo di copertina

Alcuni volumi — albi illustrati, cataloghi d’architettura, edizioni di design — forano fisicamente la carta con una **fustella**:index{term="fustelle"}. In Postext le sagome di fustella vivono in `dieCuts.shapes` e il capitolo si limita a richiamarle con `:::diecut{die="finestra"}`. Come mostra la :ref{id="die-cut"}, il motore fa aggirare automaticamente il foro al testo, rispecchia il ritaglio sul retro del foglio, aggiunge la lastra tecnica `CutContour` nel PDF da stampa e mostra in Folio 3D l’apertura che attraversa tutti i fogli interessati.

:index{term="copertina e dorso automatico"}Per la confezione, il sistema di **copertina da stampa** (`production` + `cover` + `cover.md`) compone il foglio steso completo illustrato nella :ref{id="print-cover-imposition"}: quarta di copertina, alette, segni di cordonatura, abbondanza, vernici e un **dorso calcolato automaticamente** a partire dal numero esatto di pagine del libro e dallo spessore reale della carta scelta. Se cambi carta o aggiungi venti pagine al manoscritto, la larghezza del dorso e la posizione del testo sul dorso si ricalcolano da sole, e puoi mantenere versioni diverse (per esempio *Brossura* e *Cartonato*) con proprio ISBN, codice a barre e specifiche tecniche nello stesso progetto.

## Il libro come oggetto fisico: la vista Folio 3D

Un’impaginazione è un insieme di piani bidimensionali, ma un libro finito è un oggetto tridimensionale dotato di peso, grana e luce. La vista **Folio 3D**:index{term="Folio 3D"} (`postext-folio`) — costruita su WebGL2 — prende esattamente le stesse pagine appena impaginate e le rilega su un tavolo virtuale in tempo reale.

:index{term="Folio 3D!lente"}:index{term="carte fisiche (Folio)"}In Folio puoi sfogliare le pagine una a una trascinando l’angolo, osservare la curvatura reale dei fogli vicino al dorso, attivare la lente contafili per esaminare una lettera o un microtesto, riprodurre video direttamente sulla pagina e controllare se un’illustrazione attraversa bene la piega centrale. La :ref{id="paper-stocks"} riassume le **sette carte fisiche** simulate da Folio — dalla carta Bibbia da 40 g/m² al cartoncino rigido da 1250 g/m² — ciascuna con propria opacità, lucentezza superficiale e spessore reale del blocco libro.

:index{term="inserti di carta (:::paper)"}Puoi anche scegliere tra brossura fresata (*perfect*), cartonato a dorso piatto o tondo, spirale, punto metallico o libro cartonato rigido, intercalare inserti su una carta diversa tramite `:::paper{…}` (per esempio tavole fotografiche su patinata lucida dentro un romanzo su carta avoriata) e regolare sia il piano d’appoggio sia l’illuminazione da studio per osservare dal vivo come reagiscono vernici selettive e inchiostri metallizzati ruotando il volume.

:::callout{type="try"}
Fai clic sulla scheda **Folio 3D** nella barra superiore della Sandbox. Trascina un angolo per voltare pagina, inclina il libro col tasto destro e osserva il riflesso metallico dell’oro `PANTONE 871 C` sulla copertina e sui filetti di questa guida. Poi apri **Grafica › Folio** e cambia la carta in *Avoriata di volume* per notare subito come cambiano spessore del dorso, opacità del foglio e presenza fisica del volume.
:::

## Lista di controllo prima di inviare un PDF/X in tipografia

Terminata la grafica, prima di consegnare gli esecutivi in stampa passa in rassegna questi cinque punti da **Esporta › Preparazione per la stampa** o con `postext pdf --pdfx`:

1. **Profilo colore e intento di rendering:** scegli il profilo ICC richiesto dalla tipografia (*FOGRA39* per patinata europea, *PSO Uncoated* per uso mano o *GRACoL* in America) e verifica che il limite totale d’inchiostro (*TAC*) non superi la soglia raccomandata.
2. **Abbondanza e crocini di taglio:** attiva i riferimenti di taglio con `page.cutLines` e conferma che pagine di parte, copertine, fasce di apertura e tavole al vivo sporgano di 3 mm oltre il formato finito.
3. **Nero puro sul testo corrente:** verifica nella tabella degli inchiostri che il testo principale si separi esclusivamente sulla lastra `K` in sovrastampa, evitando testo nero in quadricromia.
4. **Separazioni di tinte piatte e vernici:** apri l’ispettore delle lastre nella Sandbox e accendi o spegni ogni canale (C, M, Y, K e `PANTONE 871 C`) per confermare che solo gli elementi previsti viaggino nell’inchiostro speciale.
5. **Foglio di copertina e spessore reale:** esporta la copertina stesa con `postext cover` dopo aver fissato la carta reale in `folio.paper` affinché il dorso coincida al decimo di millimetro con la legatura definitiva.

## Dichiarare inchiostri metallizzati e vernici nella configurazione

In Postext una tinta piatta con finitura speciale si dichiara direttamente nella palette del libro; così ogni elemento che usa quel token eredita automaticamente la lastra nel PDF/X e la brillantezza fisica in Folio 3D:

:::callout{type="syntax" title="Tinta piatta metallizzata nella palette"}
```json
{
  "id": "gilt",
  "value": {
    "hex": "#d8a21b",
    "model": "spot",
    "spot": {
      "name": "PANTONE 871 C",
      "cmyk": { "c": 15, "m": 38,
                "y": 100, "k": 3 },
      "finish": { "kind": "metallic" }
    }
  }
}
```
:::

## Intercalare carte e usare Folio 3D da codice

Per inserire un fascicolo fotografico o dei risguardi su un’altra carta dentro lo stesso volume, basta racchiudere quella sezione con `:::paper` indicando tipo e grammatura (per esempio `coatedGloss` da 170 g/m²): in Folio 3D vedrai cambiare lucentezza, opacità e spessore esattamente su quei fogli mentre sfogli il libro. E se vuoi offrire un’anteprima 3D interattiva nel tuo catalogo o negozio online, il pacchetto autonomo `postext-folio` monta qualsiasi file `.postext` in poche righe di JavaScript su WebGL2, condividendo la medesima configurazione di carta, legatura e finiture già verificata nella Sandbox senza dover preparare modelli 3D separati.

:::callout{type="concept" title="PDF/X-1a o PDF/X-4 per la tua tipografia?"}
Scegli **PDF/X-4** ogniqualvolta la tipografia lavori con flussi moderni: conserva trasparenze native, livelli e colori con profilo ICC incorporato. Ricorri a **PDF/X-1a** solo se uno stampatore classico richiede trasparenze appiattite e CMYK rigoroso; Postext genera entrambi gli standard senza toccare il libro.
:::

## Prova colore a schermo (*soft-proofing*) e legature 3D

:index{term="prova colore a schermo (soft-proofing)"}La Sandbox offre una **prova colore a schermo** condivisa tra Canvas e Folio 3D che simula il punto di bianco della carta, il nero reale su carta uso mano e il gamut del profilo ICC scelto, permettendo di isolare ogni lastra (C, M, Y, K e tinte piatte) prima della stampa.

:index{term="Folio 3D!legature"}Folio 3D riproduce cinque legature reali in base a `production` e `folio`: **brossura fresata**, **cartonato** (dorso piatto o tondo), **punto metallico**, **spirale** e **libro cartonato rigido**, mostrando subito come reagiscono vernice lucida e oro metallizzato al variare della luce.

Prima di approvare la tiratura definitiva, controlla anche l’apertura reale vicino alla piega, verifica con la lente integrata che didascalie e microtesti siano leggibili in scala 1:1 e scarica il PDF di copertina con i segni di cordonatura già calcolati per la legatoria.

### Chiusura e archiviazione degli esecutivi

Prima di confermare l’ordine in tipografia, esegui **Verifiche** con il profilo di preflight attivo fino a ottenere zero avvisi e archivia accanto al PDF/X definitivo il pacchetto `.postext` completo di font e risorse: così ogni ristampa o traduzione futura riprodurrà esattamente lo stesso esemplare.
