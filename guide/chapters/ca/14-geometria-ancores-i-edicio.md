# Geometria, àncores, marques i edició en pàgina {#geometria-edicion lead="Traduir un rang del Markdown a píxels exactes a la pàgina —i recórrer el camí invers des d'un clic o una pulsació— fa possible subratllar, comentar, conservar notes després de revisions i escriure directament sobre un llibre maquetat." summary="API de geometria, àncores resistents a revisions, set marques editorials i edició directa"}

:index{term="integració!geometria i àncores"}Una de les idees més potents de Postext és que el motor no oblida d'on prové cada lletra. Cada línia del `VDTDocument` conserva el seu vincle exacte amb els índexs UTF-16 del Markdown original. Gràcies a aquesta memòria, quatre mòduls independents i componibles —geometria, àncores, marques i edició— converteixen pàgines estàtiques en superfícies plenament interactives, tant dins de `postext-viewer` com sobre el teu propi renderitzador.

## Traduir entre el Markdown i la pàgina

Les sis funcions principals de geometria s'exporten des de `postext` i `postext/geometry`. Són operacions de només lectura que no remaqueten mai el document i apliquen exactament el mateix càlcul de posició que els renderitzadors de canvas, HTML i PDF. Per això funcionen sense codi especial en text justificat, guionets de partició, escriptura bidireccional, pàgines verticals, capitulars, marcs compostos girats i bafarades de còmic, tal com il·lustra :ref{id="dev-geometry-anchors"}.

### D'un rang a les seves caixes: `rangeRects` i `caretRect`

La funció `rangeRects()` lliura un bloc `TextRect` per cada tram continu de línia que cobreix el rang, ordenat per pàgina i en ordre lògic de lectura. Si la selecció creua un salt de pàgina o barreja àrab i català a la mateixa línia, rebràs únicament els trams visuals reals. Cada fragment aporta:

- **`rect`:** la caixa delimitadora alineada als eixos del plec, suficient per a pàgines horitzontals sense rotació.
- **`quad`:** les quatre cantonades exactes del polígon seguint l'avanç de la línia. Dibuixar aquest polígon garanteix fidelitat en escriptura vertical, marcs girats i bafarades inclinades.
- **`baseline` i `fontSize`:** el segment exacte de la línia de base (ideal per a subratllats) i el cos en píxels d'aquell tram.

Per dibuixar un cursor entre dos caràcters, `caretRect()` retorna un segment `CaretLine` (`from` i `to`) ja orientat segons el marc o l'escriptura. En un salt automàtic de línia —o en una frontera bidireccional—, un mateix índex correspon a dos punts visuals: el final d'una línia i el principi de la següent. La propietat `affinity` (`'upstream'` o `'downstream'`) resol aquesta ambigüitat indicant a quin costat s'enganxa el cursor. Desar aquest camp al costat del desplaçament evita que el cursor salti de línia en tornar a pintar.

### D'un punt a la pàgina al text: `caretAt`, `wordAt` i `blockAt`

En sentit contrari, tres consultes responen a diferents granularitats a partir d'unes coordenades `(x, y)` mesurades en píxels del plec:

- **`caretAt()`** localitza la frontera entre caràcters més pròxima al clic, junt amb la seva `affinity` i el seu `blockId`. Als marges retorna `null`; si prefereixes obtenir sempre la parada de text més propera encara que l'usuari premi fora de la columna, utilitza `caretNear()`.
- **`wordAt()`** expandeix aquell punt fins a abastar la paraula completa mitjançant `Intl.Segmenter` en l'idioma del document (inclosos xinès i japonès), mantenint el resultat dins del bloc i excloent delimitadors Markdown enganxats com `**` o `_`.
- **`blockAt()`** retorna el rang íntegre del paràgraf o bloc assolit, fins i tot si es parteix entre dues columnes o dues pàgines, cosa perfecta per comentar blocs sencers.

Aquestes consultes contemplen també detalls de l'ofici tipogràfic: un clic a la meitat esquerra o dreta d'una capitular situa el cursor abans o després, la puntuació penjant CJK es resol darrere del signe i en marcs superposats preval el superior.

:::callout{type="syntax" title="Ressaltar la paraula premuda en un canvas"}
```js
import { wordAt, rangeRects }
  from 'postext';

const r = canvas.getBoundingClientRect();
const sx = doc.pages[0].width / r.width;
const sy = doc.pages[0].height / r.height;
const x = (e.clientX - r.left) * sx;
const y = (e.clientY - r.top) * sy;

const w = wordAt(doc, 0, x, y, markdown);
if (w) {
  const boxes = rangeRects(doc, w);
  paintBoxes(ctx, boxes);
}
```
:::

### Parades precises i llibres de diversos capítols

Totes les consultes comparteixen un criteri unificat sobre on es pot aturar un cursor: respecta el *kerning* real lletra per lletra, cobreix l'alçada completa al costat d'una capitular, entra als xips `:chip[…]`, recorre enunciats i opcions d'exercicis, i gira dins de títols de banda o bafarades de còmic. En canvi, les cel·les de taula, les glosses *ruby* i els números automàtics d'exercicis no admeten cursor.

Quan una pàgina composta arrossega contingut des d'un altre capítol, passa `ownChapter` i `chapter` a les opcions per distingir a quin fitxer Markdown pertany cada rang. A més, `postext/geometry` exposa primitives de baix nivell com `moveCaret()` i `blockFrameMatrix()` si prefereixes construir el teu propi cursor amb fletxes adaptades a escriptura vertical o de dreta a esquerra.

## Àncores que sobreviuen a les revisions

Un rang numèric `{ start, end }` només serveix mentre ningú no modifiqui una coma per sobre d'aquell punt. Tan bon punt l'autor afegeix dues línies a l'inici del capítol, tots els comentaris posteriors queden desplaçats i apunten a paraules equivocades.

El mòdul `postext/annotate` resol aquest problema amb funcions pures que operen directament sobre cadenes —sense DOM, sense canvas i amb resultats idèntics en navegador, worker i servidor—. En lloc d'emmagatzemar coordenades nues, desa una **àncora de text** generada amb `textAnchor()`. Aquest objecte JSON lleuger conserva el rang original, les paraules exactes i fins a 32 caràcters de context abans i després (`before` i `after`), retallats sempre sense partir parells suplents UTF-16. També admet rangs buits (`start === end`) per ancorar punts d'inserció o marcadors de lectura.

En reobrir el capítol rere una revisió externa, invoca `resolveAnchor()`. La cerca procedeix de manera determinista des d'allò més estricte fins a allò més flexible: primer comprova la posició original; si ha fallat, cerca el text amb tot el seu context; després redueix progressivament el context a la meitat (16, 8 i 4 caràcters per banda) i, com a últim intent en rangs amb text, cerca el fragment sol. No endevina mai davant d'un empat: si hi ha més d'una coincidència al nivell actiu, s'atura i lliura fins a 64 candidats. La :ref{id="dev-anchor-states"} resumeix els quatre estats possibles i com convé tractar cadascun dins del teu flux de revisió.

### Aplicar canvis controlats: `applyEdits` i `mapOffset`

Quan és la teva pròpia aplicació qui modifica el text —per exemple, en acceptar suggeriments de correcció—, no cal recercar les altres àncores a cegues. La funció `applyEdits()` aplica una llista d'edicions no solapades en una sola passada i retorna el nou Markdown, totes les àncores ja desplaçades (amb una marca `touched` si alguna edició n'ha alterat el text) i un mapa `OffsetMap` serialitzable en JSON.

Amb aquest mapa, la funció `mapOffset()` trasllada qualsevol altra posició externa —el cursor d'un col·laborador, una selecció activa o el punt de lectura— a la revisió nova triant si un punt d'inserció es queda `'before'` o `'after'` del text afegit.

A la teva base de dades, el patró més net consisteix a desar una taula de revisions de capítol (`markdown` intacte i `edit_map` opcional) i associar cada comentari a un parell capítol-revisió junt amb el JSON de l'àncora i el seu estat (`placed`, `touched`, `ambiguous` o `detached`), mantenint traçabilitat completa de cada revisió i dels seus autors.

## Set marques editorials llestes per pintar

Un cop resoltes les teves àncores sobre el Markdown vigent, arriba el moment de dibuixar-les sobre les pàgines. La funció `layoutAnnotations()` converteix una llista d'anotacions en formes vectorials llestes per pintar en canvas amb `paintAnnotations()` o superposar com a SVG mitjançant `annotationsSvg()`, a més d'identificar quina marca hi ha sota un clic fent servir `annotationAt()`.

La :ref{id="dev-annotation-marks"} mostra l'aspecte real dels set tipus disponibles i la :ref{id="dev-mark-kinds"} en detalla els camps. Totes les proporcions s'escalen al cos tipogràfic del text marcat per harmonitzar amb qualsevol mida de lletra: el ratllat creua el centre òptic de les minúscules, el subratllat respecta la línia de base (o el costat dret en escriptura vertical) i els colors per defecte garanteixen un contrast mínim de 3:1 tant sobre paper blanc com sobre fons fosc.

A més, `layoutAnnotations()` resol col·lisions automàticament a cada pàgina: empeny endavant les pastilles de substitucions o insercions que coincideixen a la mateixa línia i apila amb ordre les banderoles de notes al marge (`noteSide: 'nearest'`, `'start'` o `'end'`) perquè mai no es trepitgin ni surtin del plec.

En pàgines RTL i verticals, les marques segueixen el mateix flux sense ajustos extra: les banderoles passen al marge d'inici o fi i les pastilles giren amb el marc. A més, pots ajustar `fontFamily`, `highlightOpacity` (0,35 per defecte), `paper` (per a paper fosc) i `pages` per acotar fulls concrets. Recalcula `layoutAnnotations()` només en canviar el document o les marques, mai en cada fotograma.

En pintar al teu canvas, dibuixa la pàgina primer i les marques al damunt; com a SVG sobre imatges, cada marca porta `<g data-annotation="id" data-kind="…">` i `annotationAt()` identifica les marques sota qualsevol clic.

:::callout{type="syntax" title="Calcular i pintar marques en canvas o SVG" placement="top"}
```js
import {
  layoutAnnotations,
  paintAnnotations,
  annotationsSvg,
} from 'postext/annotate';

const shapes = layoutAnnotations(doc, [
  { id: 'r1', kind: 'highlight', range },
  { id: 'r2', kind: 'replace',
    range: r2, text: 'enviar' },
  { id: 'r3', kind: 'note',
    range: r3, label: '1' },
]);
paintAnnotations(ctx, shapes, {
  pageIndex: 0,
  scale: 2,
});
const svg = annotationsSvg(
  shapes, doc.pages[0], { pageIndex: 0 },
);
```
:::

## Escriure directament sobre la pàgina

:index{term="integració!edició en pàgina"}Mostrar pàgines i anotar-les cobreix la lectura i la revisió, però molts gestors editorials volen anar un pas més enllà: que l'autor faci clic en una columna maquetada i escrigui directament sobre el llibre com en un processador de text, veient com flueixen les línies, les columnes, les notes i els exercicis a l'instant sense abandonar mai la vista final.

Postext ofereix tres nivells d'entrada segons com emmagatzemi el document la teva aplicació:

1. **Editor clau en mà:** fes servir `createPageEditor()` o `<PageEditor>` si deses Markdown. Una sola crida coordina visor editable, worker, historial i previsió per endavant.
2. **Bucle propi sobre Markdown:** activa `editable: true` junt amb `applyEdit()` si gestiones el teu propi worker o historial.
3. **Model propi:** amb un arbre de nodes o document col·laboratiu, el visor emet esdeveniments `edit` sobre el Markdown per traduir-los a les teves operacions internes.

### La maquetació d'edició (`editing: true`)

Compondre per a impremta i compondre mentre algú tecleja exigeixen regles diferents per als espais invisibles. En impremta, Postext neteja espais sobrants al final d'una línia i descarta paràgrafs buits; en escriure, en canvi, prémer la barra espaiadora o Retorn ha de fer avançar el cursor i obrir un lloc visible on continuar teclejant.

Activar `editing: true` a `PostextContent` resol aquesta tensió sense alterar el disseny: conserva espais interns i inicials, deixa penjar espais finals (`hangingSpaces`) sense desajustar línies justificades i dona parades de cursor a paràgrafs i parts buides d'exercicis. En exportar a PDF o EPUB, compila sense `editing: true` per netejar-los.

### L'editor de pàgines i la maquetació per endavant

El mòdul `postext-viewer/editor` uneix totes aquestes peces en una experiència d'escriptura fluida (:ref{id="dev-editing-loop"}). Després de cada pulsació, `applyEdit()` actualitza el Markdown escapant sintaxi conflictiva (`syntax: 'text'`) i `createHistory()` agrupa les ràfegues en passos de desfer.

Per pintar cada lletra abans del següent fotograma de 60 Hz sense esperar el Web Worker, l'editor activa `ahead: true` (`createLayoutAhead`): recalcula localment el paràgraf actiu en **8,3 ms de mediana** (194 de 200 tecles), mentre el worker recompon el capítol complet en segon pla i `setDocument()` intercanvia pàgines sense parpelleigs.

### Control des de la interfície i desat segur

Connectar la barra d'eines és immediat: `apply()` executa qualsevol `inputType` (per exemple negreta, cursiva o inserció d'enllaç), `undo()` i `redo()` governen l'historial i `onEdit` amb `preventDefault()` protegeix zones blocades o aprovades. Per a canvis externs fes servir `setMarkdown()`, `setConfig()` i `settled()`, persisteix el text a l'esdeveniment `change` i actualitza el DOM auxiliar només a `layout`. En React, `<PageEditor>` s'importa des de `postext-viewer/editor/react` (sense arrossegar el worker si només fas servir el visor), i amb un model propi `editable: true` lliura cada tecla, enganxat i IME com a esdeveniment `edit` a punt per sincronitzar amb el teu estat col·laboratiu o arbre de documents.

:::callout{type="syntax" title="Muntar l'editor complet en una crida" placement="top"}
```js
import { createPageEditor }
  from 'postext-viewer/editor';

const ed = await createPageEditor(el, {
  markdown,
  config,
  fonts: { resolve: fontFileUrl },
});
ed.on('change', ({ markdown }) => {
  store.save(markdown);
});
ed.on('layout', ({ document }) => {
  updatePageCounter(document);
});
```
:::

### Què convé recordar abans d'activar l'edició directa

Abans d'obrir l'escriptura sobre la pàgina a la teva aplicació, comprova quatre regles senzilles:

- **Separa edició i impremta:** activa `editing: true` només mentre l'autor escriu, per conservar espais penjants i paràgrafs buits; en exportar PDF, EPUB o proves finals, compila sense aquesta marca.
- **No bloquis el fotograma d'escriptura:** persisteix el Markdown a l'esdeveniment síncron `change` (amb *debounce* cap al teu servidor), però actualitza comptadors de pàgina o taulers del DOM únicament a l'esdeveniment `layout`.
- **Reutilitza el worker entre capítols:** passa la teva instància de `createLayoutWorker()` a l'opció `worker` per no recarregar fonts ni buidar memòries cau en canviar de capítol, i recorda cridar `destroy()` en desmuntar la vista o canviar de ruta.
- **Mesura sobre capítols reals:** prova ràfegues d'escriptura, Retorn i Retrocés sobre els teus propis capítols extensos per confirmar que la latència es manté per sota d'un fotograma de 60 Hz fins i tot amb figures, taules i notes al peu actives.
- **Protegeix les zones tancades:** aprofita el filtre `onEdit` amb `preventDefault()` per blocar blocs aprovats, capçaleres legals o cites protegides mentre la resta del capítol continua sent plenament editable en directe i amb historial de desfer intacte.

Amb la geometria, les àncores, les marques i l'edició interactiva resoltes al navegador, l'últim capítol porta el mateix motor al servidor i repassa els requisits de memòria, rendiment i seguretat en producció. Si prefereixes no mantenir el teu propi flux de composició al client, allà veuràs també com automatitzar proves, exportacions i validacions des de Node o des de la línia d'ordres amb garantia de fidelitat tipogràfica absoluta entre servidor, integració contínua i pantalla del lector.
