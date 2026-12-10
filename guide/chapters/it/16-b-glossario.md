# Glossario essenziale {style="glossary" summary="Termini chiave di tipografia editoriale e del motore Postext"}

**Abbondanza (*bleed*).** Margine esterno di 3 mm che sporge oltre la linea di taglio finale affinché sfondi, fasce e fotografie arrivino al bordo rifilato senza fili bianchi.

**Affinità (*affinity*).** Valore (`upstream` o `downstream`) che risolve su quale estremità visiva cade un cursore quando un indice UTF-16 coincide con un a capo automatico o un cambio di direzione bidirezionale.

**Albero Virtuale del Documento (VDT).** Rappresentazione intermedia e immutabile di un libro impaginato, con coordinate esatte per ogni riga, glifo e figura. Tutti gli output leggono lo stesso VDT.

**Ancora di testo.** Oggetto JSON (`TextAnchor`) con intervallo UTF-16, testo e fino a 32 caratteri di contesto per lato per ritrovare le marcature dopo le revisioni.

**Area sicura (`safeArea`).** Rettangolo su una fotografia o vignetta che protegge il soggetto principale affinché il motore ritagli i bordi senza intaccare l’essenziale.

**Burasagari (punteggiatura sporgente).** Regola tipografica giapponese che consente a una virgola o a un punto di sporgere leggermente oltre il margine finale della riga per mantenere uniforme la densità.

**Capolettera (*drop cap*).** Lettera iniziale di un capitolo composta a grande corpo su più righe del primo paragrafo (`headings.levels[].dropCap`), spesso seguita da alcune parole in maiuscoletto.

**Ciclo di convergenza.** Ciclo iterativo (fino a cinque giri) in cui Postext posiziona blocchi e flottanti, rileva eventuali conflitti tipografici e applica la correzione di costo minimo fino a stabilizzare la geometria.

**Colophon.** Nota editoriale all’inizio o alla fine di un libro che raccoglie i caratteri tipografici impiegati, i dati di produzione e la licenza dell’edizione.

**Colore di parte (`band`).** Token dinamico ridefinito in ogni `:::part` con `palette` che colora pagine di parte, fasce di apertura, titoli di sezione, numeri di pagina e rimandi di quella sezione.

**Configurazione a livelli.** Meccanismo che separa le impostazioni comuni del libro (`config`) dalle piccole differenze proprie di ciascuna lingua o scrittura (`localized.<lingua>.config`) dentro uno stesso file `.postext`.

**Connettore dinamico (`connector`).** Linea retta, gomito ortogonale o albero vettoriale che unisce due cornici in una pagina composta restando agganciato anche se il testo cambia altezza.

**CSL (*Citation Style Language*).** Standard aperto usato da `postext-citeproc` per formattare citazioni bibliografiche (`[@chiave]`) ed elenchi di riferimenti secondo stili come APA, Chicago o IEEE.

**Dorso automatico.** Larghezza del dorso calcolata a partire dalle pagine reali, dallo spessore della carta (`folio.paper`) e dalla legatura (`production`).

**EPUB 3 (fisso e fluido).** Standard aperto di libro elettronico. In modalità *fissa* riproduce fedelmente la pagina stampata; in modalità *fluida* permette al lettore di scegliere corpo, font e margini su qualsiasi dispositivo.

**Fascia di apertura.** Banda superiore dichiarativa che apre ciascun capitolo con numero, occhiello, titolo e sommario al vivo nel colore della parte.

**Flottante.** Figura, tabella, video o riquadro citato con `:ref{id="…"}` che il motore colloca nel primo spazio libero successivo al rimando, mai prima della frase che lo richiama.

**Flusso continuo.** Composizione in cui paragrafi, elenchi, note e flottanti avanzano automaticamente da una colonna e una pagina alla successiva, in contrasto con le pagine composte su modelli.

**Folio 3D e numero di pagina.** Il numero stampato sulla pagina si accompagna a **Folio 3D**, il visualizzatore tridimensionale su WebGL2 che simula carta, grammatura, rilegatura, fustelle, inchiostri metallizzati e luci da studio.

**Furigana (ruby).** Piccola glossa fonetica posta sopra o accanto a un ideogramma giapponese per indicarne la lettura, scritta in Postext con la sintassi `{kanji|lettura}`.

**Fustella (`diecut`).** Taglio fisico o finestra forata su uno o più fogli, definita in `dieCuts.shapes` affinché il testo aggiri il foro e il PDF includa la lastra tecnica `CutContour`.

**Giustezza.** Larghezza utile di una colonna di testo. Per una lettura estesa e riposante conviene mantenerla tra 45 e 75 caratteri per riga.

**Grigio tipografico.** Sensazione visiva di densità uniforme offerta da un blocco di testo ben composto quando spaziatura tra parole e interlinea mantengono un ritmo costante senza fenditure bianche.

**Griglia della linea di base.** Ritmo verticale comune basato sull’interlinea del testo corrente su cui poggiano tutte le righe per restare allineate tra colonne e tra fronte e retro del foglio.

**IDML.** Formato aperto basato su XML di Adobe InDesign che Postext può esportare (per rifiniture in studio) e ispezionare migrando libri esistenti.

**Impaginazione anticipata.** Corsia rapida dell’editor (`createPageEditor`) che ricalcola il paragrafo attivo in ~8 ms mentre il Web Worker ricompone l’intero capitolo.

**Impaginazione di modifica (`editing: true`).** Modalità di composizione di `PostextContent` che conserva spazi finali sporgenti (`hangingSpaces`), spazi iniziali e paragrafi o parti vuote di esercizi come fermate reali per il cursore scrivendo sulla pagina.

**Intercolonna (*gutter*).** Spazio bianco che separa due colonne adiacenti in una pagina, oppure il margine centrale vicino alla piega del dorso in una doppia pagina aperta.

**Kashida.** Allungamento calligrafico dei tratti di legatura tra lettere arabe che consente di giustificare le righe senza spezzare parole né inserire spazi artificiali.

**Kinsoku.** Insieme di regole tipografiche del cinese e del giapponese che vietano di aprire una riga con segni di chiusura o chiuderla con segni di apertura.

**Knuth–Plass.** Algoritmo di programmazione dinamica (in WebAssembly) che valuta ogni paragrafo con scatole, colla e penalità per scegliere a capo uniformi.

**Margini speculari (`mirror: true`).** Regola che interpreta i margini come *interno* (dorso) ed *esterno* (taglio), invertendoli tra pagina pari e dispari.

**OffsetMap.** Mappa serializzabile in JSON restituita da `applyEdits()` che consente di traslare qualsiasi posizione UTF-16 (cursori, selezioni o segnalibri) da una revisione precedente alla nuova tramite `mapOffset()`.

**Orfana, vedova e riga corta (*runt*).** I tre difetti classici: prima riga isolata al piede, ultima isolata in testa e breve parola appesa alla fine del paragrafo.

**Overscan.** Pagine adiacenti sopra e sotto la vista che `postext-viewer` mantiene disegnate (due di default) per garantire scorrimento fluido con memoria controllata.

**Pacchetto `.postext`.** Archivio ZIP aperto e autonomo che riunisce `preset.json`, capitoli Markdown per lingua, risorse grafiche, font tipografici e testi di copertina (`cover.md`).

**Pagina composta.** Pagina costruita tramite modelli (`pageTemplates`) e cornici con nome (`:::frame`), griglie ripetibili e connettori, dove la forma vive nella configurazione e il testo nel Markdown.

**Parità (verso e recto).** Posizione di una pagina in un libro aperto: le pagine pari (**verso**) stanno sempre a sinistra e le dispari (**recto**) a destra.

**PDF/UA e PDF/X.** Due standard generati da Postext: **PDF/UA** assicura accessibilità agli screen reader; **PDF/X** prepara il file per la tipografia con ICC, CMYK, abbondanza e tinte piatte.

**PostextViewer (`postext-viewer`).** Pacchetto ufficiale del visualizzatore incorporabile che virtualizza il disegno su canvas a finestra scorrevole, traduce selezioni e clic in intervalli Markdown e supporta marcature, livelli e modifica dal vivo.

**Preflight.** Controllo automatico pre-stampa che verifica risoluzione delle immagini (300 dpi), spazio colore, nero puro sul testo, abbondanze e tratti sottili prima dell’esportazione.

**SCORM.** Standard di corsi interattivi compatibile con Moodle, generato dalla Sandbox a partire da libri con esercizi `:::exercise`.

**Segnaposto dinamici.** Etichette racchiuse tra parentesi graffe (come `{chapterTitle}`, `{pageNumber}` e `{attr.lead}`) che riempiono copertine, aperture e testatine direttamente dal manoscritto.

**Sillabazione (*hyphenation*).** Divisione automatica delle parole a fine riga secondo le regole della lingua per evitare vuoti nel testo giustificato.

**Slot grafico.** Composizione vettoriale dichiarativa (riquadri, filetti, immagini e testi con segnaposto) usata in copertine, aperture, pagine di parte e testatine vive.

**Sovrastampa (*overprint*).** Regola di prestampa per cui un inchiostro (come il nero del testo o una vernice) viene stampato sopra lo sfondo anziché forarlo, evitando aloni bianchi di registro.

**Spessore della carta.** Spessore fisico reale di un foglio espresso in micrometri (µm). Combinato con il numero di pagine determina la larghezza esatta del dorso nella copertina da stampa e in Folio 3D.

**Taglio (*trim*).** Formato fisico finale del libro dopo il passaggio sotto la taglierina della legatoria (per esempio 210 × 280 mm in questa guida).

**TapesKey.** Identificativo di capitolo nel worker (`createLayoutWorker`) che memorizza le misure per paragrafo e riutilizza le pagine invariate senza sfarfallii in `setDocument()`.

**Tavola (`plate`).** Illustrazione su pagina dedicata (o al vivo completo senza testatine né numeri) dopo la sua citazione.

**Testatina viva (*running head*).** Riga superiore che mostra il titolo del libro sulle pagine pari e il capitolo sulle dispari tramite segnaposto come `{chapterTitle}`.

**TextRect.** Frammento geometrico restituito da `rangeRects()` per ogni tratto continuo di riga, con riquadro `rect`, poligono esatto `quad` (per rotazione o verticale), `baseline` e corpo `fontSize`.

**Tinta piatta (*spot ink*).** Inchiostro indipendente dalla quadricromia CMYK (come `PANTONE 871 C` in questa guida) che viaggia su una propria lastra `Separation` nel PDF/X.

**Verifiche (pannello).** Controllo dal vivo nella Sandbox — equivalente a `postext check` — che segnala sbordi, contrasto insufficiente, immagini a bassa risoluzione o cornici sovrapposte con salto al Markdown.

**Vernice selettiva (*varnish*).** Finitura di stampa (lucida, satinata o opaca) applicata su un’area precisa che viaggia su una lastra dedicata e reagisce alla luce in Folio 3D.

**Verovio.** Libreria di incisione musicale vettoriale integrata su richiesta in Postext per comporre partiture scritte in ABC, MusicXML, MEI o Humdrum.

**WebMCP.** Interfaccia di strumenti della Sandbox con cui un agente IA ispeziona, verifica e modifica libri dal vivo nel browser.
