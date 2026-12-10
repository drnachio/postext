# Servidors, pipelines i pas a producció {#servidor-produccion lead="El mateix motor que compon pàgines al navegador corre sense canvis a Node, Bun, Deno i pipelines d'integració contínua. Abans de portar la teva integració a usuaris reals, convé dominar l'execució en servidor i cinc fronts clau de producció." summary="Execució en Node amb Skia, imatges anotades, CI/CD, rendiment, memòria, CSP i diagnòstic"}

:index{term="integració!servidor i CSP"}Una integració editorial rarament s'acaba a la pantalla del navegador. Tard o d'hora la teva plataforma necessitarà generar miniatures amb marques de revisió per enviar per correu, compilar PDF nocturns d'un catàleg sencer, blocar un desplegament si un capítol té un error de contrast o servir llibres pesants a milers de lectors en dispositius amb memòria ajustada.

En aquest últim capítol tanquem el cercle tècnic: primer veurem com executar Postext en servidor i en integració contínua amb resultats idèntics al visor, i després repassarem la llista completa de comprovació de producció sobre velocitat, memòria, polítiques CSP i diagnòstic pràctic d'incidències habituals.

## Postext fora del navegador: Node i CLI

Tal com resumeix :ref{id="dev-server-prod"}, disposes de dues vies complementàries per automatitzar Postext en servidor, totes dues capaces de reproduir exactament els mateixos talls de línia i folis que el visor web:

- **Biblioteques en Node, Bun o Deno.** Els paquets principals (`postext`, `postext/annotate`, `postext-pdf`, `postext-epub`, `postext/word` i `postext-idml`) funcionen en servidor tan bon punt proporciones un llenç `OffscreenCanvas` compatible. És l'opció ideal quan un script consulta comentaris a la teva base de dades per pintar proves anotades o exportacions a mida.
- **La línia d'ordres (`postext`) i els seus SDK.** El binari autònom inclou el motor, tots els exportadors, Skia i les fonts per defecte. Admet sortida estructurada `--json` i compta amb embolcalls oficials per a Python (`pip install postext`) i Rust (`cargo add postext`).

### Configurar Node amb `@napi-rs/canvas`

Per mesurar els glifs fora del navegador n'hi ha prou de registrar `@napi-rs/canvas` (basat en Skia, el mateix motor gràfic de la CLI) abans del primer `buildDocument()`. Cuida quatre detalls clau perquè les mesures coincideixin exactament amb el navegador:

1. **Aïlla les fonts del sistema.** Arrenca el procés amb la variable `DISABLE_SYSTEM_FONTS_LOAD=1` activa en importar el mòdul. Així Skia mesurarà únicament amb les fonts registrades mitjançant `GlobalFonts.register()`, evitant talls diferents entre servidors.
2. **Descomprimeix WOFF2 a SFNT.** Skia llegeix fitxers TrueType i OpenType; si les fonts d'un `.postext` venen en `.woff2`, descomprimeix-les abans amb `decompressWoff2()` de `postext-pdf`.
3. **Congela trets OpenType en estils de xifres.** Com que Skia no aplica trets dinàmicament, genera la variant amb `freezeFontFeatures()` i registra-la sota el seu nom virtual.
4. **Registra imatges i pinta en canvas explícit.** Descodifica cada imatge amb `loadImage()`, registra-la mitjançant `registerResourceImage()` i pinta sobre el teu propi canvas amb `renderPageToCanvas()`.

:::callout{type="syntax" title="Arrencada reproduïble en Node amb Skia"}
```js
import {
  createCanvas, Path2D,
  DOMMatrix, ImageData,
} from '@napi-rs/canvas';

globalThis.OffscreenCanvas = class {
  constructor(w, h) {
    return createCanvas(
      Math.max(1, Math.ceil(w)),
      Math.max(1, Math.ceil(h)),
    );
  }
};
globalThis.Path2D ??= Path2D;
globalThis.DOMMatrix ??= DOMMatrix;
globalThis.ImageData ??= ImageData;
```
:::

### Imatges anotades, informes i validació en CI/CD

Un cop carregat el llibre en Node, generar proves anotades repeteix el flux del navegador: resols cada àncora amb `resolveAnchor()`, calcules les formes amb `layoutAnnotations()`, pintes cada pàgina amb `renderPageToCanvas()` i traces les marques amb `paintAnnotations()` abans de desar cada PNG. Si ja tens pàgines netes en memòria cau, superposa `annotationsSvg()` en un informe HTML —o reuneix els PNG anotats amb `pdf-lib` per lliurar un PDF de comentaris—.

En integració contínua, l'ordre `postext check --strict --json` actua com a porta de qualitat: retorna pàgina i rang de cada avís i falla davant d'errors de contrast, desbordament o marcs solapats. Per reunir capítols paral·lels, `postext join` (o `joinBundleFiles()`) genera un únic paquet ordenat.

## Pressupost de rendiment i arquitectura fluida

Les proves automatitzades del repositori en Chrome sobre Apple M4 permeten dimensionar la teva arquitectura amb xifres reals, resumides a :ref{id="dev-perf-budgets"}. Un capítol de vint-i-set pàgines repinta un full canviat en **1,1 ms** i processa `setDocument()` en **0,7 ms**, mentre la maquetació completa en worker escala amb l'extensió del capítol (20 ms en 5 pàgines; 83–110 ms en 39).

Aquestes xifres es tradueixen en cinc regles pràctiques que marquen la diferència en producció:

- **Maqueta només el capítol actiu:** lliura l'estat `continuation` i l'`outline` del llibre per mantenir folis i referències sense recompondre tota l'obra ni afegir una passada extra d'índex rere cada tecla.
- **Mou la composició a un Web Worker.** Fes servir `createLayoutWorker()` amb un `tapesKey` estable per capítol i reutilitza la referència de `config` entre renderitzacions per no repetir-ne la resolució.
- **Evita animacions contínues en escriure.** Un bucle `requestAnimationFrame` o una animació CSS constant fa que Chrome retingui missatges del worker fins al fotograma següent, quadruplicant la latència de Retorn.
- **Actualitza el teu DOM a `layout`, no a `change`.** Modificar nodes a `change` roba entre 5 i 10 ms per tecla; fer-ho a `layout` coincideix amb el fotograma de pintat sense cost extra.
- **Habilita WebAssembly a la teva CSP.** Sense `'wasm-unsafe-eval'`, Knuth–Plass cau al suport TypeScript: el resultat visual és idèntic, però triga al voltant d'un 15 % més.

## Memòria controlada en qualsevol dispositiu

El visor manté pintades únicament les pàgines visibles més `2 * overscan` pàgines adjacents. Cada full actiu fa servir dos canvas a resolució física (`devicePixelRatio`) a quatre bytes per píxel: una pàgina de 800 × 1130 px en pantalla 2× ocupa uns 29 MB, i sis pàgines (`overscan: 2`) ronden els 170 MB —creixent amb el quadrat del zoom—. Així, un volum de sis-centes pàgines consumeix igual que un capítol de sis. En dispositius amb poca RAM aplica quatre hàbits:

1. **Ajusta `overscan` i `maxZoom`:** abaixar `overscan` a `1` o `0` (fins i tot en calent amb `setOptions()`) i acotar `maxZoom` (per defecte `8`) evita pics de memòria en ampliar.
2. **Allibera les imatges en tancar.** En canviar de llibre buida la memòria cau compartida d'imatges (límit de 256 MB) mitjançant `clearResourceImages()` o `unregisterResourceImage()` i revoca cada URL creat amb `bundleImageUrl()`.
3. **Destrueix instàncies en sortir:** invoca sempre `viewer.destroy()` i `worker.dispose()` en desmuntar.
4. **Cuida servidors amb poca RAM:** per a llibres molt llargs en Node fes servir la CLI o processa capítol a capítol.

## Seguretat, Markdown extern i política CSP

Quan tercers pugen o editen capítols en Markdown, Postext ofereix quatre proteccions de fàbrica: l'HTML incrustat (`<script>`, `<img onerror>`) s'imprimeix com a text literal sense executar-se; les imatges Markdown per URL remot s'ignoren perquè només es pinten recursos registrats per `fileId`; únicament s'accepten enllaços relatius i esquemes segurs (`http:`, `https:`, `mailto:`, `tel:`, `ftp:`), mai `javascript:`; i `openBundle()` bloca rutes que intentin escapar del ZIP (*path traversal*).

Per la teva banda, acota l'ús de CPU davant d'entrades externes: valida les propietats permeses en objectes `config`, limita la mida dels capítols, maqueta sempre en un worker i passa un `AbortSignal` a `signal` per cancel·lar compilacions lentes.

Pel que fa a la **política de seguretat de continguts (CSP)**, el visor només afegeix un `<style>` inicial i assigna els textos accessibles amb `textContent`. Si la teva política bloca estils en línia, passa el teu `nonce` o bé desactiva la injecció (`injectStyles: false`) servint el full estàtic `postext-viewer/styles.css`. La :ref{id="dev-csp-rules"} resumeix les directives necessàries.

## Accessibilitat, versions i diagnòstic ràpid

El visor neix preparat per a lectors de pantalla i teclat: anuncia cada foli i cada anotació com a botó enfocable en l'ordre de tabulació, adapta les fletxes a escriptura RTL i vertical, i tradueix totes les cadenes mitjançant `labels`. La teva aplicació completa el conjunt assegurant prou contrast en els colors personalitzats de marca i avisos clars per a notes ambigües o òrfenes.

Quant a **versions**, els paquets `postext` i `postext-viewer` avancen plegats sota versionat semàntic i `migrateConfig()` actualitza ajustos antics segons `CONFIG_VERSION`. Si un catàleg publicat ha de conservar la seva paginació històrica sense variacions en actualitzar dependències, fixa totes dues versions exactes i afegeix proves extrem a extrem en Chrome (`e2e/keys.mjs`) dins de la teva integració contínua. Comprovar els temps reals i les captures de referència sobre els teus propis capítols evita regressions silencioses de rendiment o paginació abans de cada desplegament en producció, migració d'entorn o actualització major del motor editorial.

:::callout{type="concept" title="Diagnòstic ràpid d'errors habituals"}
- **Visor en blanc d'alçada zero:** falta alçada explícita al contenidor (o `min-height: 0` en Flex/Grid).
- **Imatges com a requadres grisos:** falta `registerResourceImage()` abans de pintar, o hi ha dues còpies de `postext` al bundle.
- **Talls diferents en recarregar o en Node:** fonts no carregades abans de maquetar (`prepareFonts` / `worker.prepareFonts`), o falta `DISABLE_SYSTEM_FONTS_LOAD=1`.
- **Àncores desplaçades després de desar:** el backend ha canviat salts de línia o ha normalitzat Unicode després de crear-les.
:::

## El Receptari interactiu per a desenvolupadors

A **postext.dev/ca/cookbook** trobaràs una col·lecció de receptes breus i executables a CodePen pensades per provar cada peça per separat abans d'integrar-la al teu producte: visor de llibres complet, canvas propi sense el visor, selecció traduïda a rangs UTF-16, marques de correcció en pàgines llatines, RTL i verticals, capes SVG sobre imatges estàtiques, resolució d'àncores rere una revisió, subratllador i quadern de lectura, i edició en viu amb un o dos cursors simultanis.

Cada recepta mostra el codi íntegre en JavaScript o TypeScript sense dependències ocultes, i la referència detallada de cada opció, mètode i esdeveniment viu a **postext.dev/ca/docs/integration**.

### El teu full de ruta per sortir a producció

Abans d'activar la teva integració davant d'usuaris reals, repassa quatre fites breus: assegura't de compartir una única instància de `postext` entre la teva aplicació i el visor, comprova que les fonts es carreguen abans de mesurar tant al navegador com al worker (o en Node amb `DISABLE_SYSTEM_FONTS_LOAD=1`), verifica la teva política CSP amb `nonce` o CSS estàtic i mesura el consum real de memòria al dispositiu més modest dels teus lectors.

Amb aquesta cinquena part completes el recorregut sencer per Postext: de l'ofici tipogràfic i les pàgines compostes fins a la seva integració en aplicacions web, servidors i pipelines de publicació. Tot l'ecosistema —codi font, documentació, receptari a CodePen i aquesta mateixa guia— viu sota llicència oberta MIT a **postext.dev** i **github.com/drnachio/postext**.

:::paragraphs{style="signature"}
Projecte Postext · postext.dev · Llicència MIT
:::
