:::part{number="III" title="Més enllà del text corrent" palette="band=#1f7a6d"}
8. Pàgines compostes: plantilles i marcs
9. Còmics, partitures i exercicis interactius
:::

# Pàgines compostes: plantilles i marcs {#composed lead="No totes les pàgines són un riu continu de columnes. Els llibres de text, les fitxes tècniques, les infografies i els catàlegs es dissenyen amb marcs precisos on cada peça té el seu lloc. Postext desa l'estructura en una plantilla i les paraules al Markdown." summary="Plantilles de pàgina, marcs amb nom, cascada de desbordaments, plecs i mapes"}

Als capítols anteriors hem treballat amb pàgines de **flux continu**: escrius paràgrafs i deixes que el motor els reparteixi per columnes i pàgines l'una rere l'altra. Tanmateix, una enorme part del món editorial funciona a l'inrevés. Pensa en una doble pàgina d'un llibre de text escolar, una fitxa de consulta ràpida, una infografia de revista o un catàleg de productes: primer es dissenya l'arquitectura visual de la pàgina —una banda per al títol, una retícula de targetes, una columna lateral de dades, un mapa amb rètols— i després s'omple cada espai amb el seu contingut.

Postext resol aquest món amb les **pàgines compostes**:index{term="pàgines compostes"}, respectant la mateixa regla d'or que regeix tot el motor: **a la plantilla no hi viu cap paraula**; les posicions, mides i caixes viuen a la configuració, mentre que el text, les figures i els rètols viuen sempre al Markdown de cada capítol del llibre.

## Plantilles de pàgina, marcs i grups

:index{term="plantilles de pàgina"}Una **plantilla de pàgina** (declarada a `pageTemplates`) actua com el plànol arquitectònic d'un tipus de pàgina, mai d'una pàgina individual. Com il·lustra :ref{id="composed-template-flow"}, cada plantilla reuneix tres ingredients:

1. **Marcs (`frames`):** rectangles identificats per un nom semàntic (`title`, `lead`, `card`, `key`) amb una amplada, una alçada mínima o fixa i un estil pres dels `calloutStyles` del llibre. Així, si canvies la vora o la tipografia de la targeta als estils de requadre, totes les pàgines que fan servir aquella plantilla s'actualitzen alhora.
2. :index{term="marcs i retícules"}**Grups i retícules (`groups`):** permeten apilar marcs en vertical, alinear-los en fila o repartir una sèrie de targetes en una **retícula (`grid`)** repetible (`repeat`). Si una targeta creix perquè un text traduït és més llarg, els marcs situats a sota es desplacen automàticament amb ella sense solapar-se mai ni trencar l'alineació general.
3. **Decoració (`decoration`):** bandes de color, filets, fons geomètrics i connectors vectorials que es dibuixen un cop els marcs ocupen la seva mida final, de manera que una línia o un ombreig pot penjar de la vora inferior d'un marc variable i adaptar-se sol a qualsevol traducció o ampliació posterior del text.

:index{term="herència de plantilles (extends)"}A més, les plantilles admeten **herència (`extends`)** i **variants** per a pàgina parell i senar: quan dos tipus de pàgina només difereixen en una columna, una banda o un fons, la segona hereta la primera i declara únicament el canvi, evitant duplicar coordenades ni estils de marc a la configuració i facilitant el manteniment de col·leccions senceres.

## Com s'omple una plantilla des del Markdown

Al capítol, una pàgina composta s'obre amb quatre dos punts (`::::page{template="sheet"}`) i es tanca amb quatre més (`::::`). Dins del bloc, cada contenidor `:::frame{slot="…"}` envia el seu contingut al marc corresponent, mantenint el text net i editable sense coordenades manuals ni estils incrustats:

:::callout{type="syntax" title="Anatomia d'una pàgina composta" placement="top"}
```markdown
::::page{template="sheet"}
## Postext en una pàgina

Breu introducció al marc de flux.

:::frame{slot="card" label="Escriure"}
Markdown enriquit i directives.
:::

:::frame{slot="key" label="Dreceres"}
Prem :chip[Cmd+K] per cercar.
:::
::::
```
:::

Un detall crucial per a l'accessibilitat: l'ordre en què els lectors de pantalla, el PDF/UA i l'EPUB fluid recorren la pàgina és l'**ordre en què apareixen els blocs al Markdown**, no l'ordre en què es pinten les caixes a la pantalla. Així la lectura digital conserva sempre el sentit lògic de l'autor.

## Què passa quan el text no hi cap

:index{term="cascada de desbordament"}En l'edició real —i especialment en traduir a idiomes més extensos— un text gairebé mai no encaixa a la primera en un marc tancat. En lloc de tallar paraules a cegues o trepitjar la caixa del costat, Postext executa la **cascada de quatre passos** que mostra :ref{id="overflow-cascade"} i s'atura al primer que resol el problema:

1. **Creix i empeny:** si el marc té alçada automàtica, s'allarga i empeny ordenadament els marcs que en depenen.
2. **Cedeix espai flexible:** els marcs marcats com a compressibles cedeixen marge o espai intern per absorbir l'excés.
3. **Ajust fi (`fit`):** si el marc ho autoritza, el motor cenyeix discretament el text o la imatge dins dels límits tipogràfics permesos.
4. **Continuació i avís:** si res no n'hi ha prou, el text flueix automàticament cap a un marc enllaçat o cap a una pàgina de continuació (amb avís automàtic de l'estil *Continua a la pàgina…*) i registra l'incident al tauler **Revisió** amb un **registre de recomposició** que explica cada desplaçament fet.

## Plecs, connectors i mapes retolats

Les pàgines compostes no s'aturen en un sol full:

- :index{term="plecs a doble pàgina"}**Plecs a doble pàgina:** una plantilla pot abastar dues pàgines enfrontades com una única superfície contínua per a línies del temps, mapes panoràmics o obertures de revista, controlant quins elements poden creuar el plec i quins han de respectar el carrer central.
- :index{term="connectors dinàmics"}**Connectors dinàmics (`connectors`):** línies rectes, colzes ortogonals o arbres que enllacen dos marcs —o un marc amb un punt concret d'una fotografia— i romanen enganxats encara que el text faci créixer les caixes.
- :index{term="mapes retolats"}**Mapes i diagrames amb rètols vius (`:::figure` + `::label`):** la il·lustració es desa sense text i cada nom geogràfic o peça anatòmica s'escriu al Markdown ancorada a coordenades normalitzades de la imatge, amb línies guia i detecció automàtica de solapaments. Traduir un mapa sencer consisteix simplement a traduir les seves línies `::label`, sense tornar a obrir cap editor vectorial.

## Editar plantilles visualment al Sandbox

Tot i que pots escriure una plantilla en codi o generar-la amb un script, el Sandbox inclou un **mode Disseny** interactiu: en activar-lo sobre una pàgina composta apareixen la retícula, els marges i els límits de cada marc. Pots seleccionar una caixa, moure-la o redimensionar-la amb el ratolí mentre les seves coordenades es desen en mil·límetres, i triar si el canvi s'aplica a totes les pàgines que comparteixen aquella plantilla o si crea una variant heretada només per a la pàgina actual.

La pàgina següent n'és un exemple real: està composta amb la plantilla `sheet` definida a la configuració d'aquesta mateixa guia i omplerta directament des de les últimes línies d'aquest capítol.

## Proves d'estrès (+30 %) i verificació automàtica

En projectes amb desenes de pàgines compostes —com un llibre de text de ciències o un catàleg multilingüe— convé comprovar que cap marc no se solapa ni es desborda quan el text s'edita o es tradueix a un idioma més llarg.

L'ecosistema de Postext automatitza aquesta auditoria amb quatre comprovacions específiques integrades a `postext check` i a l'script `composed_check.py`:

- :index{term="desbordaments (frameOverflow)"}**`frameOverflow` i `frameCovered`:** assenyalen a l'instant si un marc desborda el seu espai o si una caixa queda parcialment coberta per una altra (indicant en mil·límetres exactes quant convé moure-la).
- **`labelOverlap` i `labelOverflow`:** verifiquen en cada idioma que els rètols de mapes i diagrames no es trepitgin entre si ni surtin de l'àrea de la il·lustració.
- :index{term="prova d'estrès (--stress)"}**Ordre de lectura i prova d'estrès (`--stress 1.3`):** comproven que l'HTML i el PDF etiquetat segueixin exactament l'ordre del Markdown i simulen un allargament del 30 % en tots els textos per detectar fragilitats abans de traduir.

:::callout{type="try"}
Passa a la pàgina següent (*Postext en una pàgina*), activa el mode **Disseny** a la vista prèvia del Sandbox i selecciona qualsevol de les sis targetes. Comprova com pots inspeccionar la retícula de 3 columnes i editar el text d'una targeta al tauler **Text** veient com la fitxa s'adapta al moment.
:::

## Quan triar flux continu o pàgina composta

Pots barrejar tots dos models al mateix llibre sense friccions: fes servir **flux continu** per a capítols narratius, assajos i explicacions extenses on el text es pot repartir lliurement entre pàgines, i reserva les **pàgines compostes** (`::::page`) per a làmines d'obertura, fitxes tècniques, infografies, mapes retolats o pàgines de repàs escolar l'arquitectura espacial de les quals forma part del missatge.

Una bona regla pràctica és preguntar-te si un lector perdria comprensió si dues caixes quedessin separades en fulls diferents. Si la resposta és afirmativa, una plantilla amb marcs i retícules protegeix aquesta relació visual davant d'edicions futures i traduccions més extenses, mantenint alhora intactes la tipografia, la paleta viva i l'ordre de lectura accessible de la resta de l'obra.

A la pàgina senar del davant en veuràs el resultat real: la plantilla `sheet` definida a la configuració d'aquesta guia compon les sis targetes i la banda inferior directament a partir del Markdown que tanca aquest capítol.

::::page{template="sheet"}

## Postext en una pàgina

Un llibre en Postext neix de dues peces separades: contingut net en Markdown enriquit i un disseny declaratiu en configuració. Canvia qualsevol de les dues i totes les pàgines, referències i índexs es recomponen en una fracció de segon.

:::frame{slot="card" label="1 · Escriure"}
Redacta en **Markdown enriquit** al teu editor o al tauler *Text* del Sandbox.

Fes servir títols semàntics (`#`, `##`), cites `:ref` per a figures i taules, requadres `:::callout`, notes `[^1]`, fórmules `$…$`, codi, còmics `:::strip`, partitures `abc` i exercicis `:::exercise`.

El text mai no declara mil·límetres: només expressa significat.
:::

:::frame{slot="card" label="2 · Dissenyar"}
Descriu l'estètica del llibre a la **configuració** o als taulers de *Disseny*.

Controla format, marges en mirall, retícula de línia de base, columnes, fonts, tintes planes, capitulars, portadelles de part, requadres i plantilles de pàgines compostes.

Desa qualsevol estil com a disseny reutilitzable per a tota una col·lecció.
:::

:::frame{slot="card" label="3 · Compondre"}
El motor analitza el text, mesura sobre **canvas sense tocar el DOM** (300–600× més ràpid) i talla paràgrafs sencers en WebAssembly amb **Knuth–Plass**.

Set passades en bucle equilibren columnes, eviten òrfenes, vídues i línies curtes, col·loquen flotants rere la cita i creen l'**Arbre Virtual del Document (VDT)**.
:::

:::frame{slot="card" label="4 · Revisar"}
El tauler **Revisió** i `postext check` auditen tot el llibre mentre escrius.

Detecten cites trencades, contrast insuficient (WCAG AA/AAA), fotos sota 300 ppp, glifs absents, desbordaments en marcs i text colat a la configuració.

Un clic a cada avís et porta a la línia exacta del Markdown.
:::

:::frame{slot="card" label="5 · Publicar"}
D'un únic càlcul neixen **cinc sortides** sempre sincronitzades:

- **Canvas i Folio 3D:** vista viva i llibre físic amb paper real.
- **HTML:** lectura web amb vídeos i exercicis interactius.
- **PDF i PDF/X:** document PDF/UA o plecs CMYK d'impremta.
- **EPUB 3 i SCORM:** llibre fix o fluid i cursos a Moodle.
:::

:::frame{slot="card" label="6 · Automatitzar"}
El projecte sencer viatja en un únic fitxer obert **`.postext`** amb capítols, configuració, recursos i fonts.

Compila amb `postext build --watch`, intercanvia amb **Word (`.docx`)** i **InDesign (`.idml`)**, incrusta el visor React o adapta llibres amb agents IA mitjançant **WebMCP** i `postext-port`.
:::

:::frame{slot="key" label="Dreceres i pista de lectura"}
Aquesta fitxa completa és una **pàgina composta real** (`::::page{template="sheet"}`): la banda superior, la retícula de 3×2 targetes i aquesta banda viuen a la plantilla `sheet`, i les paraules al Markdown del capítol 8. Al Sandbox, prem :chip[Cmd+F] / :chip[Ctrl+F] per cercar, :chip[Cmd+Z] per desfer i :chip[Esc] per tancar diàlegs.
:::

::::
