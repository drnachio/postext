# Come usare questa guida {style="front-double" toc="false"}

Questo manuale spiega che cos’è Postext, come funziona al suo interno e come padroneggiare i suoi strumenti, dalla scrittura del tuo primo capitolo in Markdown fino all’invio di un libro in tipografia o alla pubblicazione su schermo.

:::callout{type="concept" title="Cinque percorsi rapidi"}
- **Autori e documentazione:** capitoli 1 e 3 (Markdown), 6 (figure, tabelle e note) e 10 (Sandbox e output).
- **Grafici editoriali:** tutta la Parte II (capitoli 4–7) su griglia, colonne, palette ed edizioni multilingue.
- **Libri di testo, fumetti e musica:** capitoli 8 e 9 con modelli di pagina, balloon, partiture ed esercizi interattivi.
- **Prestampa e automazione:** capitoli 11 e 12 su CMYK, inchiostri metallizzati, Folio 3D, CLI, InDesign e agenti IA.
- **Sviluppatori e piattaforme:** Parte V (capitoli 13–15) su `postext-viewer`, geometria, ancore, modifica in pagina, Node e CSP.
:::

## Un libro composto da sé stesso

Ogni pagina che hai davanti viene composta dal motore a partire da testo semplice e da un’unica configurazione: pagine di parte in cinque colori, capilettera, testatine, diagrammi, fumetto, partitura, esercizi e indici si ricalcolano all’istante senza toccare nulla a mano.

Nella Sandbox del [sito ufficiale di Postext](https://postext.dev) puoi modificare qualunque frase, cambiare la palette o il formato della pagina e vedere tutte le colonne ribilanciarsi subito, scaricare il tuo `.postext` per Folio 3D oppure ripristinare l’originale con un clic.

:::columnbreak

## Su questa edizione

**Produzione e tipografia.** Composto in *Fraunces* (titoli e capilettera), *Lora* (testo corrente), *Bricolage Grotesque* (titoli di sezione), *Geist* (interfaccia, tabelle e didascalie) e *Geist Mono* (codice), tutti con licenza aperta SIL OFL. I diagrammi sono file SVG vettoriali disegnati a scala unificata (4 u/mm) con testo nitido e selezionabile nel PDF finale.

**Inchiostro speciale e copertina.** Il colore oro è dichiarato come tinta piatta metallizzata `PANTONE 871 C`, e la copertina fisica include riserva di vernice lucida e dorso calcolato automaticamente in base allo spessore della carta in Folio 3D.

:::callout{type="try" title="Come seguire gli esempi"}
Troverai riquadri *Provalo nella Sandbox* con brevi esperimenti su questa stessa guida e blocchi *Nel Markdown* con la sintassi esatta che produce ciascun risultato.
:::

## Open source e comunità

Postext e questa guida sono distribuiti con **licenza aperta MIT** per progetti personali, case editrici commerciali o piattaforme didattiche. Il codice sorgente, gli eseguibili della CLI, la skill `postext-port`, la documentazione tecnica completa e le discussioni della comunità vivono nel [repository ufficiale su GitHub](https://github.com/drnachio/postext), dove puoi proporre casi tipografici o condividere il tuo file `.postext`.
