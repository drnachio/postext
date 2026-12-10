# Arquitectura del llibre i edicions multilingües {#languages lead="Un llibre és molt més que una suma de capítols: necessita coberta, índex automàtic, parts amb personalitat cromàtica, capçaleres vives i la capacitat de viatjar a altres idiomes i alfabets sense duplicar la feina de disseny." summary="Anatomia del llibre, estils de capítol, ranures de disseny, parts i capes per idioma"}

Fins aquí hem cuidat el gra fi de la composició: línies, paràgrafs, columnes, figures i notes. Però un lector no obre fitxers solts: sosté un **llibre** amb ritme, jerarquia i memòria pròpia. En Postext, cada capítol viu al seu propi fitxer Markdown dins de la carpeta del projecte, i el motor els acobla en una seqüència contínua on els folis, les capçaleres, els comptadors de figures i l'índex analític flueixen de principi a fi.

La part superior de :ref{id="book-anatomy-editions"} mostra les sis peces arquitectòniques que articulen una obra completa: coberta, índex general, portadelles de part, obertures de capítol, plecs de text corrent i índex analític. Totes neixen de regles reutilitzables a la configuració, mai de pàgines dibuixades manualment una per una en un programa d'escriptori.

## Estils de títol, estils de capítol i ranures de disseny

:index{term="estils de títol"}No totes les seccions d'un llibre s'han de vestir igual. Una coberta no porta capçalera ni número de capítol; un índex sol compondre's a una columna amb colofó al peu; un apèndix tècnic pot requerir un cos lleugerament menor o tres columnes; i l'índex analític torna a dues columnes sense numerar. Cada secció demana la seva pròpia veu visual sense trencar la unitat de l'obra.

Postext resol aquesta varietat mitjançant dos mecanismes nets:

1. **Estils de títol (`headingStyles`).** En afegir l'atribut `{style="contents"}` o `{style="index"}` a un títol `#`, apliques un conjunt complet de regles per a aquella secció: si es numera o no, si entra a l'índex, si obre en pàgina parell o senar, si porta capitular (`dropCap: false`) i quin disseny d'obertura o capçalera utilitza.
2. :index{term="estils de capítol"}**Estils de capítol (`chapterStyles`).** Permeten canviar el format general d'un capítol sencer —per exemple, passar a una columna en un pròleg o canviar de paper en un quadern de làmines— heretant tota la resta del disseny principal del llibre.

Les cobertes, les portadelles, les obertures i les capçaleres vives es construeixen amb **ranures de disseny**: composicions vectorials declaratives de caixes, filets, imatges i textos amb marcadors dinàmics (`{title}`, `{chapterTitle}`, `{chapterNumber}`, `{partTitle}`, `{pageNumber}` o `{attr.lead}`). Cada peça s'ancora a la pàgina, a la sang o a una altra caixa veïna —com la banda superior d'aquest capítol, que creix sola si un títol ocupa dues línies—. Cap text del llibre no s'escriu a foc a la configuració: els marcadors llegeixen sempre del Markdown, de manera que traduir el títol d'una part o d'un capítol actualitza a l'instant la portadella, l'obertura, les capçaleres i l'índex.

:index{term="dissenys reutilitzables"}:::callout{type="concept" title="Un disseny reutilitzable per a tota una col·lecció" placement="top"}
Pots desar la configuració visual d'un llibre —paleta, tipografies, estils de títol, requadres i capçaleres— com un **disseny** independent i provar-lo en un clic sobre qualsevol altre manuscrit, o aplicar-lo des de la línia d'ordres amb `--design` per unificar una col·lecció editorial sencera.
:::

## Parts, paletes vives i índex autogenerat

:index{term="parts i paletes"}Les obres extenses es divideixen en blocs temàtics mitjançant el contenidor `:::part` amb número, títol i paleta pròpia (per exemple, `palette="band=#8f6408"`). Aquest breu bloc al principi del primer capítol de cada part produeix dos efectes potents alhora:

- **Insereix una portadella en pàgina senar:** en configurar el salt amb `always-odd`, la pàgina parell anterior queda neta en blanc per donar respir visual i la portadella obre a la dreta amb el número romà, el títol i el sumari de capítols d'aquella part.
- **Recoloreja dinàmicament tot el llibre a partir d'aquell punt:** tots els elements enllaçats al testimoni de paleta `band` —bandes d'obertura, capitulars, epígrafs, números de foli, pics i etiquetes de figures— adopten automàticament el color de la part (blau a la Part I, or a la II, verd blavós a la III, vermelló a la IV i indi a la V) sense duplicar ni un sol estil.

:index{term="índex general (:::toc)"}L'**índex general** es genera al lloc on col·loques la directiva `:::toc`. Mostra cada part amb el seu propi color, cada capítol amb el número, el títol en Fraunces, el subtítol pres de l'atribut `{summary="…"}`, punts guia i el foli exacte. A més, `toc.groups.keepTogether: true` impedeix que el rètol d'una part quedi aïllat al final de la pàgina sense els seus capítols.

## Un sol llibre, molts idiomes i escriptures

:index{term="edicions multilingües"}Traduir un llibre maquetat de manera tradicional acostuma a ser un malson: es clona el fitxer de disseny per a cada idioma i, tan bon punt algú corregeix un marge o canvia una taula, cal repetir el canvi dotze vegades a mà.

:index{term="configuració per capes"}Postext elimina aquest problema mitjançant un **únic fitxer `.postext` multilingüe** amb configuració per capes, tal com resumeix la part inferior de :ref{id="book-anatomy-editions"} i detalla :ref{id="edition-layers"}:

- **`config` (capa compartida):** desa la geometria de pàgina, la paleta, els estils de requadre, les plantilles i les regles comunes a totes les edicions. Si ajustes un marge o canvies el color de part, el canvi s'aplica a tots els idiomes alhora.
- **`localized.<idioma>.config` (capa lleugera per edició):** conté únicament els camps que difereixen en aquella llengua: el codi d'idioma (`locale`), el diccionari de partició de mots, les fonts específiques si canvia l'alfabet (grec, ciríl·lic, àrab o CJK), la direcció d'escriptura i les traduccions de peus o rètols de figures SVG.
- **`chapters.<idioma>`:** cada edició té la seva pròpia carpeta de capítols en Markdown traduïts. Les imatges sense text, les àncores de còmic i les zones segures es comparteixen una sola vegada.

## Traduir veient la pàgina real en viu

En passar de l'anglès al català o a l'alemany, un text sol allargar-se entre un 15 % i un 30 %. Com que cada edició de Postext recompon les seves columnes i els seus flotants de manera instantània, qui tradueix veu al moment si un títol salta a tres línies, si una figura es desplaça o si una targeta en una pàgina composta es desborda.

El Sandbox facilita aquesta feina mostrant al tauler **Disseny** un selector per alternar entre *Tots els idiomes* (editar la base comuna) i un idioma concret (afegir un ajust només per a aquella edició), i permet crear una nova edició lingüística des del menú del llibre sense sortir del navegador.

:::callout{type="try"}
Al tauler **Disseny › Colors**, prem sobre el color *Color de part* o obre el menú **Dissenys** i prova de previsualitzar temporalment el disseny *Novel·la* o *Revista* sobre aquest llibre. Veuràs canviar tota l'estètica editorial en un segon sense alterar una sola paraula del text; en descartar la prova, la guia recupera el seu aspecte original.
:::

## Organitzar un llibre per carpetes i capítols

Al disc, un projecte de Postext manté una estructura neta que facilita el treball en equip amb Git:

- **Capítols ordenats per idioma:** cada capítol viu al seu propi fitxer Markdown dins de la carpeta de l'idioma (`chapters/ca/`), llistat en ordre a `preset.json`. Només el primer fitxer porta bloc YAML inicial (`title`, `subtitle`, `author`) per alimentar els marcadors de la portada i de la coberta d'impremta.
- :index{term="unir llibres (postext join)"}**Unir llibres per parts (`postext join`):** quan diversos autors o traductors treballen en paral·lel sobre capítols diferents, cadascun pot lliurar un paquet parcial amb `{startAt=N}` al títol d'obertura; `postext join` integra els capítols al seu lloc, reanomena recursos en conflicte i preserva intacte el disseny comú del llibre.
- :index{term="numeració romana (:::numbering)"}**Numeració flexible (`:::numbering`):** pots obrir preliminars en números romans (`i, ii, iii`) i reiniciar la seqüència aràbiga a `1` en començar el primer capítol, sense alterar l'índex real de pàgines del PDF.

## Dissenyar capçaleres vives, folis i peus d'obertura

:index{term="capçaleres vives i folis"}Les capçaleres i peus de pàgina no són textos fixos repetits a mà, sinó **ranures de disseny**:index{term="ranures de disseny"} filtrades per paritat (`parity: "even"` / `"odd"`) i per funció de pàgina (`pages: "body"`, `"opener"` o `"blank"`):

- **En pàgines de cos:** la pàgina parell (vers) mostra el títol del llibre a l'esquerra i la pàgina senar (recte) alinea el capítol actual (`{chapterTitle}`) a la dreta sobre un filet fi, mentre el foli apareix centrat al peu en el color de la part.
- **En obertures de capítol:** la capçalera superior s'oculta per deixar respirar la banda d'obertura i el foli roman centrat al peu en la mateixa posició (`pages: "opener"`).
- **En pàgines en blanc de cortesia:** tant la capçalera com el foli se suprimeixen (`pages: "blank"`), deixant la pàgina esquerra completament neta i silenciosa abans de cada portadella i cada capítol.

## Fonts per escriptura i suports oberts

:index{term="fonts de suport"}Cada família tipogràfica cobreix un conjunt concret de glifs. Mentre les edicions llatines d'aquesta guia es componen en Fraunces, Lora, Bricolage Grotesque i Geist, les edicions grega i russa canvien automàticament a la seva capa `localized` a famílies amb cobertura completa d'aquells alfabets, i les edicions àrab, xinesa i japonesa seleccionen fonts dissenyades específicament per a la seva escriptura. Si treballes amb una tipografia comercial amb llicència restringida, la pots declarar amb `redistributable: false` i associar-li una font oberta de suport (`fallback`) amb amplada equivalent per compartir paquets sense vulnerar llicències.

## Com afegir un nou idioma a un llibre existent

Quan la teva primera edició està acabada i vols llançar una traducció, el flux de treball multilingüe de Postext es resumeix en quatre passos clars:

1. **Crea la nova edició al mateix paquet:** al Sandbox tria *Llibres › Afegir un idioma…* (o crea la carpeta `chapters/<idioma>/` al disc). No clonis mai el projecte ni dupliquis `config`.
2. **Tradueix els capítols i els peus:** tradueix els fitxers Markdown conservant intactes els identificadors (`{#engine}`, `:ref{id="…"}` i `slot="…"`), i afegeix a `localized.<idioma>.resources` únicament els peus de figura, taules i textos alternatius traduïts.
3. **Ajusta només allò que canvia en aquella escriptura:** si passes a un altre alfabet o direcció (com àrab o japonès), afegeix les famílies tipogràfiques i regles de puntuació a `localized.<idioma>.config`.
4. **Valida totes les edicions alhora:** executa `postext check --locale <idioma>` per a cada edició i verifica que cap traducció no genera avisos de glifs absents, desbordaments ni salts no desitjats.

Aquesta disciplina manté el catàleg sincronitzat: en actualitzar una il·lustració o afegir un capítol, el paquet `.postext` conserva un únic historial per a totes les llengües.

:::callout{type="concept" title="Un canvi de disseny arriba a dotze idiomes a l'instant"}
Gràcies a la configuració per capes, corregir un marge o canviar la mida dels epígrafs a `config` actualitza automàticament totes les edicions lingüístiques del llibre sense trencar les particularitats de cap alfabet.
:::

## Com es declara una capa d'idioma

Observa com resulta de compacta l'herència per capes perquè anglès i àrab convisquin amb català dins del mateix `.postext`:

```json {title="capes.json"}
"localized": {
  "en": { "config": { "locale": "en-us" } },
  "ar": { "config": { "locale": "ar" } }
}
```

A la mateixa entrada de cada idioma pots declarar `resources` per substituir únicament els peus de figura, les taules i les il·lustracions SVG amb rètols traduïts, mentre les fotografies sense text i les zones segures es continuen compartint sense duplicar ni un sol byte.

## Provar dissenys alternatius sense risc

Des de **Disseny › Dissenys** al Sandbox pots previsualitzar qualsevol estil desat (*Novel·la*, *Manual*, *Revista*) o aplicar-lo des del terminal amb `--design`; si no et convenç, descartes la prova sense tocar el text ni les traduccions. Aquest mecanisme permet que una mateixa editorial publiqui una col·lecció sencera amb una identitat coherent o ofereixi edicions de butxaca i edicions il·lustrades a partir d'un únic manuscrit.

Aquest mateix principi de separació entre contingut i forma ens permetrà fer un salt més enllà a la Part III: abandonar el text corrent tradicional per construir pàgines compostes per plantilles, còmics retolats, partitures musicals i quaderns d'exercicis interactius.
