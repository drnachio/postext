# Scrivere in Markdown editoriale {#markdown lead="Tutto questo libro è scritto in testo semplice con un pugno di estensioni pulite e leggibili. Si modifica comodamente in qualunque editor, vive in Git senza attriti ed esprime che cos’è ogni parte del testo, mai su quale millimetro cade." summary="Sintassi di base, estensioni editoriali, citazioni, riquadri, codice e buone pratiche"}

Prima di esplorare i meccanismi tipografici del motore conviene padroneggiare il linguaggio con cui dialoghi con lui: il **Markdown arricchito di Postext**:index{term="Markdown arricchito"}. Se hai già scritto un file `README` o appunti in Markdown, conosci già più di metà strada. Le estensioni aggiunte da Postext obbediscono sempre alla stessa filosofia: esprimere tutto ciò che serve a un vero libro — figure numerate, note a piè di pagina, riquadri, indici, formule o esercizi — mantenendo il testo perfettamente leggibile anche senza anteprima.

La :ref{id="markdown-to-page"} mostra a colpo d’occhio questa traduzione diretta: ogni segno semplice che scrivi nel file `.md` attiva una regola precisa della configurazione e si trasforma automaticamente in un elemento impaginato.

## La base: Markdown chiaro e pulito

Per il corpo abituale di un libro basta il repertorio classico:

- **Titoli su sei livelli** (`#` fino a `######`): riservano il livello `#` al titolo del capitolo e `##`, `###` alle sue sezioni. La gerarchia reale del testo alimenta automaticamente l’indice generale e le testatine vive.
- **Enfasi in linea:** usa `**grassetto**`, `_corsivo_` (o `*corsivo*`), `***grassetto corsivo***`, codice in linea tra apici inversi, apice con `^testo^`, pedice con `~testo~` e barrato con `~~testo~~`. Quando devi stampare letteralmente uno di questi simboli (per esempio `\$25`), anteponi semplicemente una barra inversa (`\*`).
- **Elenchi e citazioni:** elenchi puntati (`-`) o numerati (`1.`) annidati fino a cinque livelli usando due spazi per livello, e citazioni in blocco con `>`. Un dettaglio utile: gli elenchi conservano il numero iniziale e ogni voce si scrive su una sola riga.
- **Righe vuote tra blocchi:** separa sempre con una riga vuota i paragrafi dagli elenchi, dai contenitori delimitati, dalle citazioni e dalle direttive. Così il parser distingue senza ambiguità dove termina ciascun blocco.

:::callout{type="concept" title="Che cosa NON è il Markdown di Postext"}
A differenza di CommonMark o GitHub Flavored Markdown, Postext **non usa tabelle con barre verticali (`|`), né HTML incorporato, né immagini in linea `![](...)`, né filetti `---`**. Tabelle e figure sono *risorse* riutilizzabili con didascalia, numerazione e posizionamento propri, citate con `:ref` o inserite con `::resource` per condividerle tra più edizioni senza toccare il testo né duplicare immagini.
:::

## Estensioni editoriali: la cassetta degli attrezzi completa

Un libro deve esprimere molto più di paragrafi ed elenchi. La :ref{id="document-format"} raccoglie tutte le estensioni disponibili in un’unica tabella di riferimento, organizzate in quattro famiglie facili da ricordare:

1. :index{term="riferimenti incrociati"}**Attributi sui titoli (`{…}`).** Dopo qualsiasi titolo puoi aggiungere un ancoretto (`{#engine}`) per i rimandi interni, uno stile dedicato (`{style="cover"}`), un sommario di apertura (`{lead="…"}`), una sintesi per l’indice (`{summary="…"}`) oppure `{toc="false"}` per escluderlo dal sommario.
2. :index{term="interruzioni di pagina (:::pagebreak)"}:index{term="spazio verticale (:::space)"}:index{term="direttive di blocco"}**Direttive di blocco (`:::nome`).** Una riga autonoma che esegue un’azione strutturale in quel punto: `:::toc` genera l’indice generale, `:::index` compone l’indice analitico, `:::pagebreak` inserisce un salto pagina con parità opzionale, `:::columnbreak` passa alla colonna successiva e `:::space{lines=2}` apre uno spazio verticale esatto in righe di griglia — non impilare mai righe vuote per creare aria.
3. :index{term="contenitori delimitati"}**Contenitori delimitati (`:::blocco` … `:::`).** Racchiudono uno o più paragrafi assegnando loro un ruolo editoriale preciso: `:::callout` apre riquadri, `:::part` avvia una pagina di parte e cambia il colore di parte, `:::paragraphs` cambia stile a un gruppo di paragrafi, `:::columns` bilancia più colonne affiancate, `:::verse` rispetta ogni a capo poetico, `:::exercise` crea attività didattiche e `::::page` definisce una pagina composta su modello.
4. :index{term="maiuscoletto (:smallcaps)"}**Segni in linea (`:segno[…]`).** Arricchiscono parole precise senza spezzare il flusso: `:chip[Esc]` disegna un tasto, `:chip[attivo]{style="state"}` mostra uno stato, `:mark[idea chiave]` evidenzia il testo con una banda colorata, `:swatch` inserisce un campione cromatico :swatch{color="#2b4acb"} in linea, `:smallcaps[Secolo XXI]` applica vero maiuscoletto e `:tab` allinea colonne con tabulatori. Tutti questi elementi ereditano tipografia, proporzioni e contrasto dalla configurazione centrale, così cambiare un tono nella palette aggiorna subito decine di occorrenze nell’intero libro senza mai toccare i capitoli né duplicare gli stili locali.

## Citare figure, tabelle, capitoli e bibliografia

Una delle idee più potenti di Postext è che **non collochi mai una figura a mano in mezzo a una frase**. Immagini, diagrammi SVG, tabelle e video si dichiarano come *risorse* con un identificativo univoco, e nel Markdown basta richiamarli con `:ref{id="…"}`.

La prima volta che compare `:ref{id="markdown-to-page"}` nel capitolo, il motore fa due cose insieme: stampa la sua etichetta numerata (*Figura 3.1*) nel colore di parte e programma la risorsa affinché flotti nel primo spazio libero dopo quella frase. Se la citi di nuovo due paragrafi dopo, stampa solo l’etichetta senza duplicare l’immagine. Se invece una risorsa deve stare esattamente in un punto fisso (un fregio o una piccola tabella non numerata), usa `::resource{id="…"}` su una riga dedicata.

:index{term="bibliografia (CSL)"}Lo stesso segno `:ref` serve per i **riferimenti incrociati** a qualsiasi capitolo o sezione provvista di identificativo come `{#engine}`: `:ref{id="engine"}` stampa numero e titolo, mentre con `style="page"` stampa il numero di pagina aggiornato automaticamente (*vedi pagina 10*). Per lavori accademici, Postext supporta anche citazioni bibliografiche in stile Pandoc (`[@knuth1984]`), formattate con CSL e raccolte alla fine tramite `:::bibliography`.

## Note a piè di pagina, link su carta, matematica e codice

- **Note a piè di pagina:** scrivi `[^id]` accanto alla parola annotata e definisci il testo più in basso nel capitolo con `[^id]: Testo della nota.` Il motore numera le note in ordine di lettura e le ancora al piede della stessa colonna in cui compaiono.
- :index{term="link con QR su carta"}**Link pensati per carta e schermo:** scrivi sempre link standard `[testo](https://…)`. In HTML ed EPUB funzionano come collegamenti normali; su carta e in PDF, la configurazione `links.print` può convertirli automaticamente in note al piede con URL abbreviato e codice QR inquadrabile, senza sporcare il testo con indirizzi lunghi.
- **Matematica in sintassi LaTeX:** le formule in linea stanno tra segni di dollaro (`$a^2 + b^2 = c^2$`) e le equazioni centrate tra doppi segni (`$$…$$`), disegnate come vettori nitidi in tutti gli output.
- :index{term="codice evidenziato"}**Blocchi di codice:** usa tre apici inversi con il linguaggio e attributi opzionali di titolo, numerazione delle righe ed evidenziazione. Nulla dentro il blocco viene interpretato come Markdown, quindi non occorre fare escape; l’evidenziazione sintattica integrata copre inoltre oltre trenta linguaggi con contrasto WCAG verificato su carta e schermo:

```js {title="libro.js" lineNumbers highlight="4"}
import { openBundle, buildBundle }
  from 'postext';

const doc = await openBundle('g.postext');
const vdt = await buildBundle(doc, {
  locale: 'it',
});
console.log(vdt.pages.length);
```

I colori della sintassi, lo sfondo del blocco e i numeri di riga si configurano una sola volta in `codeStyle`, così tutti i listati del libro condividono lo stesso contrasto accessibile.

## Cinque abitudini per scrivere a favore del motore

Scrivere per un motore editoriale richiede di abbandonare un paio di abitudini ereditate dai programmi di videoscrittura:

1. **Non inserire a capo manuali né spazi multipli** per «aggiustare» la caduta di una frase; lascia lavorare il divisore di paragrafi e i tabulatori.
2. **Rispetta i livelli dei titoli in ordine** (`#`, poi `##`, poi `###`): non saltare da `#` a `####` solo perché preferisci un corpo più piccolo.
3. **Usa `:::space` invece di impilare righe vuote** quando desideri una pausa visiva intenzionale tra scene o prima di una firma.
4. **Descrivi ogni immagine con testo alternativo (`altText`)**: migliora l’accessibilità del PDF/UA e dell’EPUB senza alcuno sforzo aggiuntivo.
5. **Affidati al pannello Verifiche:** se dimentichi di chiudere un riquadro, scrivi un `:ref` inesistente o lasci una nota orfana, il motore ti indicherà la riga esatta prima di pubblicare.

:::callout{type="try" placement="top"}
Nel pannello **Testo**, aggiungi un blocco `:::callout{type="concept"}` con una frase tua al termine di questa sezione, seguito da `:::` su una riga a parte. Vedrai comparire subito il riquadro con il suo sfondo caldo e il titolo nel colore di parte.
:::

## Esempio completo: un capitolo reale dall’inizio alla fine

Per fissare quanto appreso, osserva come si combinano i blocchi più comuni in un capitolo breve e perfettamente valido. Nota la riga vuota intorno a ciascun blocco e l’assenza totale di coordinate visive scritte a mano:

```markdown {title="01-luce.md"}
# La luce e il colore {
  lead="Come l’occhio percepisce lo spettro."
}

L’esperimento della :ref{id="prisma"} mostrò
che la luce bianca unisce più colori[^1].

:::callout{type="concept"}
La lunghezza d’onda si misura con $\lambda$.
:::

[^1]: Newton pubblicò i suoi saggi nel 1704.
```

## Errori comuni all’inizio (e come evitarli)

Quando si arriva da editor Markdown tradizionali, ci sono cinque inciampi ricorrenti facilissimi da prevenire fin dal primo giorno:

- **Attaccare un elenco o un blocco sotto un paragrafo senza riga vuota:** il parser lo assorbirà nel paragrafo precedente. Lascia sempre una riga vuota prima e dopo ogni elenco, riquadro o formula `$$`.
- **Iniziare un paragrafo con un anno seguito da un punto** (come `1978. Knuth pubblicò…`): il Markdown lo interpreta come un elenco numerato. Riformula la frase o anteponi il carattere invisibile `U+2060`.
- **Usare il trattino corto invece del trattino lungo nei dialoghi:** un trattino breve seguito da spazio (`- Ciao`) crea un elenco puntato; nei dialoghi usa sempre il trattino lungo tipografico (`—Ciao`) o le virgolette caporali.
- **Scrivere tabelle con barre verticali (`|`):** in Postext le tabelle sono risorse strutturate in JSON o modificabili dal pannello **Risorse**, il che permette fusioni di celle, stili globali e divisione automatica tra pagine.
- **Mescolare più capitoli in un unico file enorme:** dividere il libro in un file Markdown per capitolo accelera la composizione incrementale, facilita le revisioni con Git e consente di aprire ciascun capitolo con il proprio stile o parità.

:::callout{type="concept" title="Un solo testo per tutti gli output"}
Se mantieni il tuo Markdown libero da trucchi visivi — senza a capo forzati né spazi manuali —, quello stesso file produrrà senza ritocchi un libro stampato impeccabile, una pagina web leggibile su telefono e un EPUB fluido accessibile.
:::

Padroneggiato il linguaggio di scrittura, nella Parte II passiamo al mestiere tipografico classico: come il motore scolpisce ogni riga, bilancia le colonne affiancate e governa libri multilingue complessi.
