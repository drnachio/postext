# Fumetti, partiture ed esercizi interattivi {#comics lead="A prima vista, un fumetto, una partitura musicale e un quaderno di esercizi sembrano estranei a un motore di testo. Eppure tutti e tre condividono la stessa essenza: contenuto strutturato in testo semplice a cui Postext applica regole precise di lettering, incisione e correzione." summary="Strisce e tavole a fumetti, notazione musicale con Verovio, dodici esercizi e SCORM"}

:index{term="Verovio (partiture)"}Uno dei tratti che distinguono Postext da qualsiasi altro motore editoriale è la capacità di comprendere pubblicazioni che combinano narrativa e altri linguaggi visivi: il fumetto, la musica scritta e la didattica interattiva. In tutti e tre i casi la disciplina del motore resta identica: illustrazioni e stili vivono nelle risorse e nella configurazione, mentre sceneggiatura, note musicali e quesiti con le relative risposte vivono nel Markdown del capitolo.

## Fumetti: vignette, balloon e traduzione senza ritocchi

Nella produzione tradizionale dei fumetti, tradurre un’opera in un’altra lingua obbliga a cancellare a mano il testo fuso nei disegni e a rifare il lettering di ogni balloon in un programma grafico. Postext capovolge quel flusso:index{term="fumetti"} partendo da **illustrazioni pulite prive di testo**.

:index{term="strisce a fumetti (:::strip)"}Su ciascun disegno si marcano una sola volta l’area sicura di ritaglio, la posizione della bocca di ogni personaggio parlante e le zone del volto che i balloon devono rispettare. Poi la sceneggiatura si scrive nel capitolo dentro `:::page` (per una tavola intera) o `:::strip` (per una striscia flottante dentro un articolo), suddividendo la gabbia con una sintassi compatta come `30 [30 | 20 | *] / *` ed elencando ogni battuta su una riga (`editor: …`, `sfx: …`).

Il motore esegue il lettering:index{term="lettering"} di tutti i balloon con un corpo uniforme, plasma sagome ovali equilibrate, orienta la coda verso la bocca di chi parla, unisce battute consecutive dello stesso personaggio in balloon bilobati e **non rimpicciolisce mai il carattere** per forzare un testo lungo. Nelle edizioni arabe o giapponesi (manga), inverte automaticamente l’ordine di lettura da destra a sinistra — componendo persino in verticale — senza ritoccare un solo disegno.

La striscia della :ref{id="guide-strip"} è stata letterata dal vivo durante la composizione di questo capitolo: le tre immagini sono prive di parole e i dialoghi nascono da tre righe di Markdown.

:::strip{split="* | * | *" span=page placement=top caption="Striscia letterata automaticamente da Postext. Le tre illustrazioni senza testo sono condivise tra tutte le lingue; i balloon e l’onomatopea nascono da tre righe nel Markdown di questo capitolo." type=figure id=guide-strip}
::panel{art=strip-proof}
editor: La traduzione tedesca sfora di una riga a pagina 212!
::panel{art=strip-screen}
designer: Tranquilla: sistemiamo il paragrafo, non l’intera pagina.
::panel{art=strip-book}
sfx: PLAF!
:::

## Partiture musicali incise dal testo

Anche la **notazione musicale**:index{term="notazione musicale"} si scrive direttamente nel capitolo tramite blocchi delimitati, esattamente come un frammento di codice. Postext supporta quattro formati standard della comunità musicale:

- **ABC:** compatto, leggibile e rapidissimo da digitare per melodie, metodi e canzonieri.
- :index{term="notazione musicale!ABC e MusicXML"}**MusicXML:** il formato di scambio esportato da MuseScore, Dorico, Sibelius e Finale.
- **MEI:** lo standard accademico per edizioni critiche e musicologia.
- **Humdrum:** ampiamente diffuso nell’analisi armonica e nel repertorio corale.

Al suo interno Postext impiega **Verovio** (il motore di incisione della Music Encoding Initiative) per incidere la partitura alla larghezza esatta della colonna, suddividere brani lunghi in sistemi che passano di colonna in colonna e di pagina in pagina senza mai spezzare un pentagramma ed esportare ogni nota come vettore puro con testo alternativo accessibile. Inoltre l’incisore musicale viene caricato su richiesta solo quando il libro contiene partiture, così un romanzo non paga mai quel peso aggiuntivo.

La melodia seguente nasce da sei righe di notazione ABC scritte in questo stesso file:

```abc {alt="Breve melodia in sol maggiore in tempo di tre quarti"}
X:1
M:3/4
L:1/8
K:G
D2 | G2 B2 d2 | c2 A2 F2 | G4 B2 | A4 D2 | G2 B2 d2 | e2 c2 A2 | G6 |]
```

## Esercizi e quaderni: dalla carta all’aula digitale

:index{term="edizione docente"}:index{term="soluzioni"}Impaginare a mano un libro di testo ricco di attività è una delle operazioni più esposte a errori: gli spazi da riempire devono avere la stessa lunghezza per non svelare la soluzione, le scelte devono conservare lo stile della collana, il fascicolo delle soluzioni deve coincidere con ogni consegna e l’edizione docente deve stampare le risposte in inchiostro evidenziato.

In Postext ogni attività si scrive dentro un blocco `:::exercise` … `:::`:index{term="esercizi"} in un Markdown che qualunque insegnante legge a colpo d’occhio. Un elenco con caselle (`- [ ]` / `- [x]`) crea un quesito a scelta multipla; le parole tra doppie quadre (`[[risposta]]`) diventano spazi vuoti con tratto calibrato; le frecce (`A -> B`) costruiscono esercizi di abbinamento. La :ref{id="exercise-types"} riassume i **dodici tipi di esercizio** supportati dal motore, inclusi crucipuzzle, cruciverba e operazioni aritmetiche in colonna generati automaticamente.

I tre blocchi seguenti sono esercizi reali su questa guida. Nel PDF escono pronti da compilare a matita; nella vista HTML e in EPUB puoi rispondere e verificare subito il risultato:

:::exercise{level=1}
Quale elemento si definisce sempre nella configurazione di Postext e mai dentro il Markdown di un capitolo?

- [ ] Il testo di titoli e paragrafi
- [x] Il colore della fascia di ciascuna parte
- [ ] Quale figura è richiamata da una frase
:::

:::exercise{bank level=2}
Completa le frasi usando la banca di parole. Avanzano due termini:

1. Una figura flotta nel primo spazio libero dopo il suo [[rimando]].
2. L’algoritmo Knuth–Plass valuta l’[[intero]] paragrafo.
3. Una pagina composta si appoggia a un [[modello]].

::bank[margine | colonna]
:::

:::exercise{level=2}
Collega ogni formato di output alla sua destinazione naturale:

- PDF/X -> Tipografia professionale
- EPUB 3 -> Lettore elettronico
- SCORM -> Piattaforma didattica
:::

## Soluzioni, edizione docente e corsi SCORM

:index{term="esercizi!suggerimenti e soluzioni"}Ogni esercizio correggibile genera le proprie **soluzioni** (con suggerimenti `:::hint` e spiegazioni `:::solution`). Una sola impostazione decide dove compaiono le risposte: nascoste, subito sotto, a fine capitolo, in un capitolo finale `:::solutions` oppure sovrapposte a colori per produrre un’**edizione docente** senza duplicare file.

In HTML ed EPUB lo studente risponde su schermo con correzione immediata e supporto per screen reader. Per piattaforme come **Moodle**, la vista **SCORM**:index{term="SCORM"} impacchetta il libro come corso standard che registra pagine visitate, punteggio e tentativi mantenendo l’impaginazione stampata.

:::callout{type="try"}
Passa alla vista **HTML** nella barra superiore della Sandbox e rispondi ai tre esercizi di questa pagina. Premi *Verifica* per vedere la correzione interattiva e torna poi a **PDF** per confrontare la versione stampabile.
:::

## Come si scrive una striscia a fumetti nel Markdown

Sebbene la striscia della :ref{id="guide-strip"} sembri opera di un letterista, il suo sorgente occupa otto righe: `split` divide la larghezza in tre vignette (`* | * | *`), `::panel` collega ogni disegno muto e ciascun personaggio prende la propria ancora:

```markdown {title="striscia-esempio.md"}
:::strip{split="* | * | *" span=page}
::panel{art=strip-proof}
editor: Sfora di una riga!
::panel{art=strip-screen}
designer: Sistemiamo il paragrafo.
::panel{art=strip-book}
sfx: PLAF!
:::
```

:index{term="fumetti!tipi di balloon"}I tipi di balloon si scelgono tra parentesi graffe accanto al parlante — per esempio `maya{whisper}:` per sussurro, `maya{thought}:` per pensiero, `maya{shout}:` per urlo o `caption:` per una didascalia narrativa — senza toccare mai la geometria della vignetta né l’immagine originale.

## Come si scrivono esercizi con suggerimenti e soluzioni

Un blocco `:::exercise` accetta livello (`level=1..3`), icone di attività, banca di parole `::bank[…]` e blocchi opzionali `:::hint` (suggerimento a schermo) e `:::solution` (spiegazione per le soluzioni):

```markdown {title="esercizio-esempio.md"}
:::exercise{level=2}
Completa: un paragrafo si taglia [[intero]].

:::hint
Ricorda come lavora Knuth–Plass.
:::

:::solution
Knuth–Plass valuta tutte le righe del
paragrafo prima di fissare gli a capo.
:::
:::
```

## Pubblicare un libro didattico come corso su Moodle

Per docenti ed editori scolastici, il passaggio dalla carta all’aula virtuale implica di solito impaginare due volte lo stesso programma. Con l’esportazione **SCORM** di Postext, il pacchetto generato conserva intatta l’estetica del libro — tipografia, figure vettoriali, formule matematiche, partiture e pagine composte — aggiungendo il tracciamento standard SCORM 1.2 / 2004: avanzamento delle pagine lette, punteggio ponderato degli esercizi, controllo dei tentativi e feedback accessibile da tastiera e screen reader.

:::callout{type="concept" title="Un solo manoscritto, quattro prodotti editoriali"}
Da un unico quaderno in Markdown puoi consegnare insieme il **libro stampato per lo studente**, l’**edizione docente** con soluzioni a colori, l’**EPUB 3 interattivo** e il **corso SCORM** per la piattaforma didattica.
:::

## Personalizzare gli stili di fumetti, musica ed esercizi

Ognuno di questi tre formati speciali eredita la personalità visiva della pubblicazione attraverso il proprio blocco dedicato in configurazione, senza modificare alcun capitolo:

- **Nei fumetti (`comics`):** definisci font e corpo unici del lettering (`lettering`), gli stili di balloon (dialogo, pensiero, sussurro, urlo e onomatopea `sfx`), lo spessore degli spazi tra vignette e la direzione artistica (`artDirection: "rtl"` per i manga).
- **Nella musica (`scoreStyle`):** scegli il font di incisione musicale (Bravura, Leland o Petaluma), la dimensione del pentagramma in millimetri, la numerazione delle battute e la spaziatura tra sistemi.
- **Negli esercizi (`exerciseStyles`):** personalizzi il contrassegno numerato (quadrato, arrotondato o circolare nel colore di parte), i segni di scelta multipla (cerchi, caselle o lettere), lo spessore dei tratti vuoti, i simboli di difficoltà e il riquadro della banca di parole.

Così un corso di lingue, un metodo di solfeggio o una collana di graphic novel mantengono la medesima coerenza estetica del resto del catalogo editoriale.

## Lettura guidata in EPUB e importazione musicale

:index{term="fumetti!lettura guidata EPUB"}Esportando un fumetto in EPUB 3 fisso, Postext sfrutta le coordinate di ogni vignetta per generare la **lettura guidata (*Guided View*)**: sugli schermi piccoli il lettore avanza vignetta dopo vignetta nell’ordine corretto (occidentale o manga) senza zoom manuale.

In modo analogo, le partiture create con MuseScore, Dorico o Sibelius si salvano come risorse `score` in formato MusicXML o MEI, si richiamano nel testo con `:ref{id="…"}` e vengono numerate automaticamente con didascalia dedicata, testo alternativo accessibile e spezzatura pulita dei sistemi lungo le colonne e le pagine del libro.
