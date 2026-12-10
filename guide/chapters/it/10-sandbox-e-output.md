:::part{number="IV" title="Dallo schermo alla tipografia" palette="band=#c0452f"}
10. La Sandbox e gli output digitali
11. Prestampa, finiture e il libro in 3D
12. Flussi professionali, automazione e comunità
:::

# La Sandbox e gli output digitali {#output lead="La Sandbox riunisce in un’unica finestra il manoscritto, la grafica e sei anteprime dal vivo. Da quello stesso albero geometrico nascono gli output digitali di Postext: Canvas interattivo, HTML accessibile, PDF taggato con moduli ed EPUB 3." summary="Interfaccia della Sandbox, le sei viste, Canvas, HTML, PDF/UA ed EPUB 3"}

Sebbene Postext sia un motore programmabile integrabile in qualunque applicazione o eseguibile su server, il modo più intuitivo per impararlo e progettare un libro è la **Sandbox**:index{term="Sandbox"} su **postext.dev**. Non richiede installazione né account: il motore gira interamente nel browser, i progetti si salvano localmente sul tuo dispositivo e ogni modifica si riflette all’istante sulla pagina reale.

In questa quarta parte passiamo dalla composizione pura alla consegna finale. Cominciamo esplorando l’ambiente interattivo della Sandbox e i quattro output digitali che nascono dallo stesso albero virtuale — Canvas, HTML accessibile, PDF/UA con moduli ed EPUB 3 fisso o fluido — prima di affrontare la prestampa professionale.

## Un percorso visivo nella Sandbox

Come mostra la :ref{id="sandbox-ui"}, l’interfaccia si articola attorno a tre aree sincronizzate tra loro:

- **Barra laterale (a sinistra):** concentra sette pannelli specializzati — **Libri** (gestione progetti, preset di esempio e importazione di `.postext`, `.docx` e `.idml`), **Capitoli** (struttura e riordino), **Testo** (editor Markdown con barra strumenti, ricerca globale e annulla per capitolo), **Grafica** (oltre cinquecento parametri raggruppati e filtrabili), **Risorse** (figure, tabelle, aree sicure e font), **Verifiche** (controllo continuo con salto diretto a ciascun avviso) ed **Esporta** (download degli output e link condivisibili).
- **Editor sincronizzato (centro-sinistra):** evidenzia la sintassi di Postext, indica il capitolo attivo e ricorda il cursore in ogni file. Un clic su qualsiasi riga dell’anteprima sposta immediatamente il cursore dell’editor su quella frase esatta.
- **Visualizzatore a sei schede (a destra):** consente di passare con un clic tra **Canvas**, **PDF**, **Folio 3D**, **HTML**, **EPUB 3** e **SCORM** senza lasciare il capitolo su cui stai lavorando.

La Sandbox offre inoltre due modalità complementari sul visualizzatore: la modalità **Contenuto** (modificare parole, cifre e rimandi) e la modalità **Grafica** (fare clic direttamente su un titolo, una testatina, un riquadro o una cornice di pagina composta per aprirne le impostazioni o trascinarne la geometria in millimetri). Funziona anche su smartphone e tablet tramite pannelli scorrevoli per rivedere bozze ovunque.

:::callout{type="concept" title="Un componente incorporabile nel tuo sito" placement="top"}
:index{term="postext-sandbox (React)"}La Sandbox non è un sito chiuso: viene distribuita come pacchetto React `postext-sandbox`, così qualsiasi piattaforma editoriale, portale educativo o CMS può incorporare l’editor completo con propri stili, lingue e preset senza dipendere da server esterni.
:::

## Quattro output digitali da un unico albero (VDT)

Il grande rompicapo dell’editoria multicanale consiste nel tenere allineate l’edizione stampata, quella web e l’e-book. In Postext questo problema svanisce perché tutti i renderer leggono lo stesso Albero Virtuale del Documento (VDT), come sintetizza la :ref{id="output-targets"}.

### Canvas: modifica istantanea dal vivo

:index{term="Canvas (renderer)"}Il renderer **Canvas** disegna ogni pagina direttamente sulla tela del browser usando le coordinate reali del VDT. Supporta zoom fino al 400 %, vista a doppie pagine affiancate, sovrapposizione della griglia della linea di base, crocini di taglio e anteprima degli inchiostri speciali. È lo stesso renderer che alimenta le texture nitide della vista 3D Folio e genera immagini JPEG o PNG da script.

### HTML: lettura web senza attriti

:index{term="HTML (renderer)"}Il renderer **HTML** traduce il VDT in markup semantico pulito — incapsulato in *Shadow DOM* quando viene incorporato in un’app — con due modalità di lettura: **vista fedele alla pagina** (riproduce colonne e impaginazione originali) e **lettura continua adattabile** (ideale per telefoni, con regolazione del corpo e tema chiaro o scuro). In HTML i video si riproducono direttamente, i link sono cliccabili senza generare codici QR stampati e gli esercizi consentono di rispondere e autocorreggersi dal vivo.

### PDF accessibile (PDF/UA) e moduli interattivi

Il pacchetto `postext-pdf` costruisce il file **PDF** direttamente dalle metriche reali del VDT — senza passare mai dalla funzione «Stampa su PDF» del browser. Ciò garantisce controllo assoluto su font incorporati (con subset automatici WOFF2/TrueType/OpenType per mantenere file leggeri), vettori SVG nativi, link interni nell’indice, segnalibri di navigazione e precisione submillimetrica.

Inoltre ogni PDF generato da Postext nasce **accessibile di serie (PDF/UA-1)**:index{term="PDF!accessibile (PDF/UA)"} include un albero completo di tag strutturali (`H1`–`H6`, `P`, `L`, `Table`, `Figure`), ordine di lettura reale, lingua del documento, testi alternativi su immagini e formule, e contrassegna testatine ripetute e punti guida come artefatti affinché uno screen reader non interrompa mai la lettura ad alta voce.

Quando il documento è una scheda amministrativa, un esame o un questionario, i chip interattivi con attributo `field` diventano **campi compilabili nativi del PDF** (testo, numeri, caselle di controllo, elenchi a discesa e campi calcolati che sommano o calcolano medie automaticamente), disegnati esattamente con la tipografia e lo stile del libro.

### EPUB 3: impaginazione fissa e libro fluido

Il pacchetto `postext-epub` esporta file **EPUB 3**:index{term="EPUB 3"} validi e verificati in due modalità complementari messe a confronto nella :ref{id="epub-renditions"}:

- :index{term="EPUB 3!layout fisso"}**Layout fisso (*Fixed Layout*):** conserva ogni pagina, colonna, figura, doppia pagina e lettering dei fumetti esattamente come su carta. È la scelta naturale per manuali illustrati, libri scolastici con pagine composte, riviste, albi illustrati e fumetti (con lettura guidata vignetta per vignetta).
- :index{term="EPUB 3!libro fluido"}**Libro fluido (*Reflowable*):** ricompone la struttura semantica affinché il lettore scelga corpo, famiglia tipografica, margini e modalità notturna su qualsiasi dispositivo e-ink, preservando note a comparsa, tabelle, matematica, indice interattivo ed esercizi compilabili.

:::callout{type="try"}
Nella barra superiore della Sandbox, premi **EPUB 3** per esaminare questa stessa guida alternando tra *Layout fisso* e *Fluido*. Poi apri **Esporta** e osserva come puoi scaricare qualunque output — incluso il file aperto `.postext` — con un solo clic.
:::

## Moduli interattivi e campi calcolati nel PDF

:index{term="moduli nel PDF"}In manuali tecnici, quaderni di laboratorio, schede amministrative o prove d’esame, un libro stampato richiede spesso spazi che il lettore possa compilare direttamente al computer. In Postext non serve aprire Acrobat a posteriori per disegnare caselle a mano: qualsiasi segno `:chip` con attributo `field` diventa un campo AcroForm nativo del PDF.

```markdown {title="modulo.md"}
Nome: :chip[ ]{field="nome"}
Quantità: :chip[0]{field="qta"}
Prezzo: :chip[12]{field="prezzo"}
Totale: :chip[0]{calc="qta*prezzo"}
```

I campi supportano testo libero, numeri, caselle di spunta, selettori di opzioni e formule automatiche (`sum`, `avg`, `min`, `max` o espressioni aritmetiche) che si ricalcolano da sole in Acrobat, Firefox e nei principali visualizzatori moderni, disegnati con la stessa famiglia tipografica e palette del libro.

## Accessibilità reale senza lavoro aggiuntivo

:index{term="accessibilità (EAA)"}Rispettare l’European Accessibility Act (EAA) e lo standard **PDF/UA-1** richiede di solito ore di tagging manuale dopo l’esportazione da strumenti classici. In Postext l’accessibilità discende direttamente dal modello semantico del documento:

- Ogni livello di titolo genera il proprio tag `H1`–`H6` e la propria voce nei segnalibri del PDF.
- Elenchi, tabelle con intestazioni, note al piede, citazioni e figure recano i propri tag strutturali e il testo alternativo (`altText`).
- Formule matematiche e partiture musicali includono descrizioni leggibili, mentre testatine ripetute, numeri di pagina e punti guida dell’indice sono dichiarati artefatti per non disturbare la lettura vocale.

## Incorporare la Sandbox o il visualizzatore nella tua app

Se sviluppi una piattaforma web — un CMS editoriale, uno strumento di documentazione o un portale didattico — puoi integrare sia il visualizzatore leggero (`postext-viewer`) sia l’editor completo (`postext-sandbox`) con un unico componente React:

```tsx {title="Editor.tsx"}
import { PostextSandbox }
  from 'postext-sandbox';

export function EditorLibro() {
  return (
    <PostextSandbox
      locale="it"
      initialMarkdown={capitolo}
    />
  );
}
```

Il componente gira interamente nel browser dell’utente, rispetta la lingua scelta e permette di iniettare i tuoi preset aziendali, le raccolte di font e i gestori di salvataggio verso il tuo server.

## Condividere bozze e generare immagini via script

Oltre a incorporare l’intera Sandbox, l’ecosistema offre strumenti agili per i flussi web quotidiani:

- **Link permanenti e progetti condivisi:** la Sandbox può aprire direttamente un preset in una determinata edizione tramite parametri URL (`#preset=mio-libro&lang=it`), permettendo a un redattore di inviare una bozza revisionabile via e-mail in un solo link.
- **Immagini di pagina da script:** qualsiasi ambiente Node, Bun o Deno può renderizzare copertine, miniature di catalogo, estratti promozionali o doppie pagine di anteprima in JPEG o PNG alla risoluzione desiderata tramite `postext images` oppure chiamando `renderPage()` su un canvas lato server con la stessa precisione tipografica.

:::callout{type="concept" title="Stessa geometria su schermo, server e tipografia"}
Tanto il visualizzatore web quanto lo script lato server e l’esportatore tipografico consumano esattamente lo stesso VDT: una copertina generata sul server coincide al pixel con la pagina 1 del PDF finale.
:::

## Validazione prima della pubblicazione negli store

I file prodotti da `postext epub` includono manifest OPF 3.0, navigazione XHTML, metadati di accessibilità e font incorporati validi per superare **EPUBCheck** al primo passaggio su store digitali e biblioteche. Prima di consegnare l’edizione definitiva, conviene aprire l’EPUB generato su almeno due dispositivi diversi (tablet ed e-reader), controllare che le note a comparsa, le formule matematiche e i rimandi interni funzionino senza intoppi e verificare nel pannello **Verifiche** che tutte le figure dispongano di testo alternativo e contrasto sufficiente.

Risolti tutti gli output digitali a partire da un unico calcolo deterministico, il capitolo seguente affronta il passaggio dal monitor alla carta fisica: prestampa PDF/X, profili colore ICC, nero puro sul testo, inchiostri metallizzati, fustelle, copertine con dorso automatico e simulazione fotorealistica del volume rilegato in Folio 3D.
