:::part{number="V" title="Integració i desenvolupament" palette="band=#4a3b7c"}
13. Integrar Postext a la teva aplicació
14. Geometria, àncores, marques i edició en pàgina
15. Servidors, pipelines i pas a producció
:::

# Integrar Postext a la teva aplicació {#integracion lead="Postext no és només un editor visual ni una eina de terminal: és un nucli modular en TypeScript pensat per incrustar pàgines reals de llibre dins de gestors editorials, aplicacions de lectura, plataformes educatives i fluxos de publicació." summary="Model Markdown i UTF-16, paquets i entrades, càrrega de llibres, Web Workers i postext-viewer"}

:index{term="integració!arquitectura i visor"}Fins aquí hem fet servir Postext com a autors, dissenyadors o tècnics de preimpressió. Tanmateix, molts equips construeixen productes propis sobre el motor: un gestor de continguts on autors i correctors revisen galerades en directe, una biblioteca digital on cada lector subratlla passatges i conserva les seves notes entre edicions, o una plataforma docent que compon llibres interactius des de la seva base de dades.

Aquesta cinquena part està escrita per a qui desenvolupa aquests sistemes. En els pròxims tres capítols veurem com encaixen els paquets oficials, com carregar llibres i fonts sense blocar la interfície, com traduir qualsevol clic a posicions exactes del text i com desplegar en producció amb garanties sòlides de rendiment, memòria i seguretat des del primer dia de posada en marxa del teu producte, sense sorpreses en escalar.

## Dues famílies de producte i una frontera clara

Tot i que existeixen aplicacions molt diverses construïdes sobre Postext, la majoria respon a un d'aquests dos escenaris:

- **Sistemes editorials i de revisió.** Un CMS o plataforma de correcció on diversos perfils redacten, comenten i aproven llibres. L'equip necessita previsualitzar pàgines reals, seleccionar una frase per deixar una observació o proposar un canvi entre línies i retrobar aquell comentari després de reescriure el capítol.
- **Aplicacions de lectura i estudi.** Un lector digital, un portal educatiu o una biblioteca que mostren llibres ja tancats. Els seus lectors alternen entre una i dues pàgines, subratllen passatges en colors, mantenen un quadern lateral de notes i reprenen la lectura on la van deixar.

Tots dos perfils comparteixen exactament els mateixos paquets perquè l'API manté una frontera de responsabilitat deliberadament nítida, resumida a :ref{id="dev-integration-arch"}. **Postext s'ocupa de la composició tipogràfica, la geometria i el traçat; el teu sistema conserva el control absolut del negoci.**

No trobaràs usuaris, permisos, estats d'aprovació ni fils de comentaris dins de cap paquet oficial. La teva aplicació emmagatzema els registres a la seva pròpia base de dades i els tradueix a quatre primitius que el motor sí que comprèn: un **rang** del Markdown, una **àncora** amb context, una **anotació** visual i una **edició** de text.

:::callout{type="concept" title="Dues regles d'or del model d'integració"}
**1. El Markdown és la teva font de veritat.** Cada capítol viu al teu emmagatzematge junt amb la configuració, les fonts i els recursos. Tota resposta del motor remet sempre a aquell text original.

**2. Els rangs són índexs UTF-16 per capítol.** Un rang té la forma `{ start, end }` amb `end` exclòs, comptant des de zero i incloent el *frontmatter*. Així, `markdown.slice(start, end)` retorna les paraules exactes. Desa sempre l'identificador del capítol al costat de cada rang.
:::

## Paquets, punts d'entrada i instal·lació

El nucli (`postext`) i el visor (`postext-viewer`) es publiquen de manera sincronitzada a npm i a JSR (`@postext/postext` i `@postext/viewer`). Com que el visor declara `postext` com a dependència entre parells, convé instal·lar tots dos plegats per garantir que la teva aplicació comparteixi **una única instància** del motor en memòria.

Aquest detall resulta crucial: `postext` manté un registre d'imatges descodificades, fonts i memòries cau per instància de mòdul. Si un gestor de paquets duplica el motor sota dues rutes diferents, el visor no veurà les imatges registrades pel teu codi. Amb npm o Bun fes servir els paquets d'npm; Deno i pnpm resolen una sola còpia des de JSR, i a *esm.sh* afegeix `?deps=postext@<versió>` a la importació del visor.

Cada paquet exposa diversos punts d'entrada per carregar només allò necessari, resumits a :ref{id="dev-entrypoints"}.

:::callout{type="syntax" title="Inici mínim amb fonts i visor"}
```js
import { buildDocumentWithFonts }
  from 'postext';
import { createViewer }
  from 'postext-viewer';

const cfg = {
  page: {
    width: { value: 120, unit: 'mm' },
    height: { value: 170, unit: 'mm' },
  },
};
const doc = await buildDocumentWithFonts(
  { markdown },
  cfg,
);
const view = createViewer(el, {
  document: doc,
  markdown,
});
```
:::

## Carregar llibres, fonts i imatges

:index{term="VDT (arbre virtual del document)"}Totes les consultes de geometria, marques i renderització parteixen de l'objecte `VDTDocument` retornat per `buildDocument()`. És una funció síncrona i tolerant a incidències: davant d'una referència trencada o una font absent aplica un suport i registra l'avís a `doc.contentWarnings` amb el seu tipus, pàgina i posicions al Markdown.

Si treballes amb paquets `.postext`, el mòdul `postext/bundle` simplifica tot el cicle. La crida `openBundle()` obre el ZIP, aplica `migrateConfig()` si prové d'una versió antiga i retorna capítols, configuració, recursos, fitxers i idioma. Després, `loadBundleFonts()` i `registerBundleImages()` preparen fonts i imatges, i `buildBundle()` maqueta tots els capítols en seqüència. En sentit invers, `createBundle()` empaqueta els teus registres en un `.postext`.

### Fonts llestes abans de mesurar i imatges

En maquetar, Postext mesura cada paraula amb les variants tipogràfiques carregades en aquell instant; si una font encara s'està baixant, mesurarà amb un suport del sistema i produirà salts de línia erronis. Fes servir `prepareFonts()` amb una funció `resolve` —que només baixa les famílies, pesos i blocs `unicode-range` emprats— o `buildDocumentWithFonts()`, que prepara les fonts i repeteix la composició si descobreix una variant que falta. A més, `onFontsChanged()` avisa si una variant arriba després.

Amb les imatges n'hi ha prou amb les dimensions declarades durant la composició, però en pintar en canvas cal registrar cada fitxer amb `registerResourceImage()` o `registerSvgImage()`. Si una imatge acaba de baixar-se després del primer pintat, n'hi ha prou de cridar `viewer.repaint()`.

### Encadenar capítols i maquetar en un Web Worker

:index{term="Web Worker"}En un llibre extens evita recompondre tots els capítols rere cada canvi: maqueta només el capítol actiu passant-li l'estat `continuation` (pàgines prèvies, paritat i comptadors) i l'`outline` del llibre (títols i índexs). Així manté els seus folis i referències sense pagar el cost de tota l'obra.

Perquè la interfície no pateixi mai bloquejos amb capítols llargs, el mòdul `postext/worker` ofereix `createLayoutWorker()`, que compon fora del fil principal amb dues optimitzacions clau pensades per a llibres extensos:

- **Memòria cau per `cacheKey`:** desa els vuit últims capítols maquetats per reobrir seccions a l'instant.
- **Cintes per `tapesKey`:** grava les mesures per paràgraf i retorna les mateixes referències d'objecte per a les pàgines intactes, accelerant els repintats del visor.

Recorda que un Web Worker no veu les fonts carregades a la pàgina principal: transfereix les variants amb `prepareFonts()` o `registerFonts()` del mateix worker. Les imatges només intervenen en pintar i no cal enviar-les mai al worker.

:::callout{type="note" title="No normalitzis el Markdown al vol"}
Tots els índexs compten unitats UTF-16 sobre la cadena exacta lliurada al motor, inclosos els retorns `\r` i caràcters fora del pla bàsic (dues posicions). Si el teu backend altera salts de línia o aplica normalització Unicode en desar, desplaçarà les àncores: normalitza una sola vegada en importar.
:::

## El visor de pàgines (`postext-viewer`)

El paquet `postext-viewer` munta una vista desplaçable i accessible sobre qualsevol contenidor HTML amb alçada explícita (com `height: 80vh`, o `flex: 1; min-height: 0` en Flex o Grid). Perquè un llibre de sis-centes pàgines consumeixi la mateixa memòria que un capítol breu, només manté pintades les pàgines visibles més un marge `overscan` per dalt i per baix (dues per defecte), alliberant els canvas en sortir d'aquesta finestra.

Les opcions habituals es canvien en calent amb `setOptions()` sense reiniciar el visor: `zoom` (`'fit-width'`, `'fit-page'` o numèric), `trim: true` (oculta sangs i marques conservant les coordenades), `spread: 'facing'` (dobles pàgines enfrontades segons l'enquadernació) i `labels` (etiquetes accessibles en el teu idioma).

En arribar una nova composició, `setDocument()` compara el document pàgina a pàgina: els fulls intactes no parpellegen ni desmunten capes, mentre els modificats es pinten en un canvas auxiliar i s'intercanvien sense moure la vista.

### Esdeveniments, capes personalitzades i frameworks

Subscrivint-te amb `viewer.on()` reps cada interacció traduïda a rangs del Markdown. Distingeix els dos esdeveniments de selecció: `selectionchange` s'emet mentre l'usuari arrossega (ideal per activar botons) i `select` una sola vegada en deixar anar el punter o fer doble clic (ideal per obrir un menú o formulari). Amb `controlledSelection: true` o `preventDefault()` a `selectionrequest` pots filtrar qualsevol selecció. Altres esdeveniments clau són `click`, `hover`, `annotationclick`, `pagechange`, `zoomchange` i `documentchange`.

Amb `addLayer()` pots superposar sobre cada pàgina traçats propis en canvas (`paint`) o nodes DOM (`mount` i `update`) que neixen i es desmunten al ritme de la finestra pintada. Per a React, `postext-viewer/react` ofereix `<PostextViewer>`, que sincronitza props i esdeveniments sense reconstruir la instància; a Vue, Svelte o Angular n'hi ha prou de muntar-lo sobre el node del DOM i cridar `destroy()` en desmuntar.

## Aplicacions de lectura i estudi

Qui construeix un lector electrònic o una plataforma d'estudi aplica les mateixes peces en tres patrons directes:

1. **Ajust a paraules completes.** En rebre `select`, amplia el rang mitjançant `wordRangeAt()` —compatible amb xinès i japonès— i filtra els esdeveniments amb `source === 'api'` per evitar rebots en actualitzar la selecció.
2. **Barra flotant i quadern.** Fes servir `rangeRects()` junt amb `pageToClient()` per situar una barra de colors sobre el passatge, recol·locant-la a `scroll` i `zoomchange`. Des del tauler lateral, `revealAnnotation()` centra cada nota i `pageLabel` lliura el foli real (inclosos números romans).
3. **Punt de lectura estable.** En una edició fixa n'hi ha prou de desar `scrollPosition` (`pageIndex` i `fraction`). Si ha de sobreviure a edicions corregides, combina `caretNear()` amb una àncora buida i recupera'l amb `revealOffset()`.

Si el teu producte ja renderitza pàgines pròpies, el capítol següent detalla la geometria, les àncores, les marques i l'edició directa.
