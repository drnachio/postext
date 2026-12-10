# Flussi professionali, automazione e comunità {#tools lead="La Sandbox è soltanto una porta d’ingresso. Attorno al motore convivono un formato di file aperto, una riga di comando rapidissima, ponti bidirezionali con Word e InDesign, agenti di intelligenza artificiale e una comunità aperta con licenza MIT." summary="File .postext, CLI, Word e InDesign, WebMCP, skill postext-port e roadmap"}

:index{term="WebMCP"}Quando una redazione o uno studio tecnico adotta Postext in produzione, deve integrarlo nella propria routine quotidiana: controllo di versione in Git, autori che consegnano bozze in Word, grafici che rifiniscono dettagli in InDesign, pipeline di integrazione continua che compilano un PDF a ogni *commit* e assistenti IA capaci di migrare interi cataloghi senza violare le regole tipografiche.

## Un libro intero in un solo file: `.postext`

Al centro dell’ecosistema vive il formato **`.postext`**:index{term="formato di file (.postext)"}, la cui struttura e le cui connessioni sono sintetizzate nella :ref{id="bundle-ecosystem"}. In realtà è un archivio ZIP aperto, trasparente e facile da ispezionare, composto da quattro elementi ordinati:

- **`preset.json`:** il manifest centrale che racchiude metadati, configurazione condivisa, livelli per lingua, tabelle strutturate ed elenco ordinato di capitoli, risorse grafiche e font tipografici.
- **`chapters/<lingua>/*.md`:** i capitoli in puro testo Markdown, ideali per la revisione con `git diff` e la modifica in parallelo.
- **`resources/`:** diagrammi SVG, fotografie, fotogrammi video e master PDF per la stampa.
- **`fonts/` e `cover.md`:** i caratteri tipografici incorporati (`.woff2`, `.ttf` o `.otf`) insieme ai testi di quarta di copertina e del dorso che alimentano sia la copertina da stampa sia la vista Folio 3D.

Lo stesso file `.postext` si apre direttamente nella Sandbox web, si compila da terminale, si carica da codice con `openBundle()` e si scambia via e-mail o repository senza link interrotti né font smarriti.

## La riga di comando (`postext`) e la modalità osservazione

:index{term="riga di comando (postext)"}Per automatizzare pubblicazioni o lavorare dal tuo editor preferito (VS Code, Neovim, Cursor o Antigravity), Postext mette a disposizione un **eseguibile autonomo multipiattaforma** (`postext`, disponibile anche tramite `npx postext-cli`). Non dipende da alcun browser installato: esegue il motore completo e genera immagini, PDF/X, EPUB 3, HTML, DOCX o IDML in pochi secondi.

:index{term="modalità osservazione (--watch)"}La :ref{id="cli-commands"} raccoglie i comandi essenziali. Spicca in particolare l’opzione **`--watch`**: mantiene motore e font caricati in memoria e, ogni volta che salvi un capitolo o rigeneri `preset.json`, ricompone l’intero libro in meno di un secondo scrivendo i JPEG delle pagine sotto revisione insieme a tutti gli avvisi di `check`, pronto per iterare rapidamente senza cambiare finestra né perdere il segno.

:::callout{type="syntax" title="Flusso rapido da terminale"}
```bash
# 1. Verifica gli avvisi sull’intero libro
postext check mio-libro/ --locale it

# 2. Impagina dal vivo (pagine da 6 a 9)
postext build mio-libro/ --pages 6-9 \
  --images /tmp/p --watch

# 3. Esporta PDF/X ed EPUB 3 fluido
postext pdf mio-libro/ --pdfx -o st.pdf
postext epub mio-libro/ --reflow -o lb.epub
```
:::

## Convivenza con Word (`.docx`) e InDesign (`.idml`)

Nessuna casa editrice cambia strumenti dall’oggi al domani. Per questo Postext dialoga in entrambe le direzioni con i formati più diffusi nel settore:

- :index{term="Word (.docx)"}**Microsoft Word (`.docx`):** importa bozze preservando titoli, enfasi, note a piè di pagina, elenchi, immagini e tabelle senza perdere la struttura semantica. Nel verso opposto, `postext docx` produce un documento Word con stili reali e puliti affinché un correttore lavori con le revisioni e le correzioni rientrino poi nel progetto.
- :index{term="InDesign (.idml)"}**Adobe InDesign (`.idml`):** `postext idml` esporta il libro completo con pagine mastro, griglie, stili di paragrafo e carattere, cornici collegate, immagini e font — potendo preservare esattamente gli a capo di Postext (`--lines keep`) oppure lasciarli ridisporre al compositore di InDesign (`--lines reflow`). Nella direzione inversa, `postext import-idml` analizza un pacchetto InDesign e redige un inventario fedele di stili, storie, tinte piatte e risorse per pianificare una migrazione pulita verso Postext senza trascinare cornici manuali.

Questo ponte bidirezionale evita scelte drastiche: la redazione può scrivere e correggere in Markdown o Word, impaginare automaticamente con Postext e aprire l’`.idml` in studio solo quando un committente richiede ritocchi specifici.

## Agenti IA: WebMCP e la skill `postext-port`

:index{term="skill postext-port"}Postext è progettato fin dall’origine per collaborare con agenti di intelligenza artificiale in due modi complementari:

1. **WebMCP nella Sandbox:** aprendo la Sandbox in un browser compatibile, l’editor espone strumenti strutturati con cui un assistente può ispezionare capitoli, correggere avvisi di Verifiche, regolare parametri grafici o controllare pagine composte in tempo reale, sempre con cronologia di annullamento e conferma prima di azioni distruttive.
2. **La skill `postext-port`:** un insieme aperto di guide, script di misura e validatori (`lint_project.py`, `composed_check.py`, `port_audit.py`) che insegna a qualunque agente a convertire un PDF, un file Word o un pacchetto InDesign in un progetto Postext pulito, verificando ogni pagina renderizzata rispetto all’originale e garantendo che nessun testo resti nascosto nella configurazione. Il :ref{id="skill-tutorial"} mostra questo flusso all’opera su un libro reale.

## Roadmap, valori e licenza aperta

Postext avanza lungo quattro grandi fasi riassunte nella :ref{id="development-phases"}. Il nucleo di composizione, il formato arricchito, il supporto multilingue in cinque scritture, le pagine composte, i fumetti, le partiture, gli esercizi, la prestampa PDF/X e Folio 3D funzionano già in produzione. Ciò che segue — note marginali sincronizzate, testo su entrambi i lati di una figura centrale e modifica collaborativa — viene progettato e discusso apertamente su **github.com/drnachio/postext**.

Il progetto si ispira a tre principi chiari: **fedeltà al mestiere tipografico** prima delle scorciatoie, **leggibilità del formato e del codice** affinché ogni libro resti apribile anche tra vent’anni, e **apertura totale con licenza MIT**, che consente di usare, adattare e integrare Postext liberamente in progetti personali, editoriali commerciali o piattaforme didattiche. Se vuoi contribuire, puoi aprire una *issue* con un caso tipografico complesso, condividere un progetto grafico o migliorare questa stessa guida.

## I primi passi per creare oggi il tuo primo libro

Se vuoi passare dalla lettura alla pratica in meno di dieci minuti, segui questo percorso collaudato:

1. **Apri la Sandbox su postext.dev** e crea un nuovo progetto oppure parti da questa guida per sperimentare senza timore (puoi sempre ripristinare l’originale).
2. **Scegli un progetto grafico di base** (*Romanzo*, *Manuale* o *Rivista*) e regola tre costanti chiave: formato di pagina, numero di colonne e palette di due o tre colori.
3. **Scrivi o importa il primo capitolo** in Markdown arricchito (oppure trascina un `.docx` esistente) usando titoli gerarchici, una figura citata con `:ref` e un riquadro `:::callout`.
4. **Esamina l’intero libro in Canvas e Folio 3D:** controlla ogni doppia pagina affiancata, azzera gli avvisi nel pannello **Verifiche** e controlla contrasto e risoluzione.
5. **Esporta e conserva il tuo `.postext`:** scarica il PDF pronto per la stampa, l’EPUB 3 e il pacchetto aperto `.postext` per archiviarlo in Git o condividerlo con il team.

## Dove la comunità porta più valore

Postext cresce grazie a competenze molto diverse, e non serve scrivere codice per dare un contributo concreto:

- **Tipografi e grafici editoriali:** condividendo convenzioni nazionali, prove su libri reali, preset di collana e proposte per affinare il bilanciamento di pagine e tabelle.
- **Redattori e docenti:** documentando esigenze concrete di libri scolastici, fumetti, partiture e corsi SCORM, o collaudando traduzioni dell’interfaccia e della documentazione.
- **Sviluppatori:** affrontando ticket con etichetta `good first issue`, migliorando gli adattatori Word/InDesign, aggiungendo test di regressione visiva o creando integrazioni con piattaforme web e strumenti di pubblicazione.

Ogni contributo conta perché la tipografia vive nei dettagli reali: un segno di punteggiatura, una lingua nuova o una collana esigente rivelano sempre miglioramenti preziosi per l’intera comunità. Anche condividere un piccolo estratto che riproduce un caso limite in una *issue* rafforza la suite di regressione visiva a beneficio di migliaia di pubblicazioni in tutto il mondo.

:::callout{type="concept" title="Un formato pensato per durare decenni"}
Un libro in Postext è testo semplice leggibile da esseri umani, JSON aperto e immagini standard dentro uno ZIP senza cifratura né dipendenze proprietarie. Qualunque cosa accada al software tra vent’anni, i tuoi libri resteranno tuoi: potrai aprirli, leggerli, versionarli in Git e ricomporli senza dipendere da nessuno.
:::

## Risorse ufficiali per approfondire

- **Documentazione:** l’indirizzo **postext.dev/it/docs** raccoglie il riferimento completo di configurazione, pagine composte, CJK/arabo, guide all’integrazione e decine di ricette pronte da copiare nei tuoi progetti.
- **Repository e download:** su **github.com/drnachio/postext** trovi il codice sorgente MIT, gli eseguibili della riga di comando, le note di rilascio e le discussioni della comunità.
- **Preset di esempio:** nel pannello **Libri** della Sandbox puoi aprire romanzi classici, manuali scientifici, riviste, fumetti e volumi in arabo, cinese e giapponese per studiarne la configurazione reale e riutilizzare ogni tecnica nelle tue opere.
- **Guide alla migrazione:** sia il comando `postext import-idml` sia la skill `postext-port` includono esempi commentati passo dopo passo per trasferire collane esistenti senza perderne l’identità editoriale.

Ora hai tutti gli strumenti per scrivere, progettare, verificare e pubblicare il tuo primo libro con rigore editoriale. Apri la Sandbox, importa una bozza esistente o avvia un capitolo vuoto e lascia che il motore componga subito la tua prima doppia pagina completa.

E se il tuo obiettivo è fare un passo in più e incorporare pagine vive, annotazioni o modifica diretta nella tua applicazione web o sul server, la Parte V ti guida passo dopo passo lungo tutta l’API di integrazione, il visualizzatore `postext-viewer`, la geometria UTF-16 e il rilascio in produzione con solide garanzie di prestazioni e sicurezza.
