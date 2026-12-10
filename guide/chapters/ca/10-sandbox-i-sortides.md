:::part{number="IV" title="De la pantalla a la impremta" palette="band=#c0452f"}
10. El Sandbox i les sortides digitals
11. Preimpressió, acabats i el llibre en 3D
12. Fluxos professionals, automatització i comunitat
:::

# El Sandbox i les sortides digitals {#output lead="El Sandbox reuneix en una sola finestra el manuscrit, el disseny i sis vistes prèvies vives. Des d'aquest mateix arbre geomètric neixen les sortides digitals de Postext: Canvas interactiu, HTML accessible, PDF etiquetat amb formularis i EPUB 3." summary="Interfície del Sandbox, les sis vistes, Canvas, HTML, PDF/UA i EPUB 3"}

Tot i que Postext és un motor programable que es pot integrar en qualsevol aplicació o executar en un servidor, la manera més intuïtiva d'aprendre'l i dissenyar un llibre és el **Sandbox**:index{term="Sandbox"} a **postext.dev**. No requereix instal·lació ni compte d'usuari: el motor corre completament al teu navegador, els projectes es desen localment al teu equip i cada canvi es reflecteix a l'instant a la pàgina real.

En aquesta quarta part passem de la composició pura al lliurament final. Comencem recorrent l'entorn interactiu del Sandbox i les quatre sortides digitals que neixen del mateix arbre virtual —Canvas, HTML accessible, PDF/UA amb formularis i EPUB 3 fix o fluid—, abans d'abordar la preimpressió professional en impremta.

## Un recorregut visual pel Sandbox

Com mostra :ref{id="sandbox-ui"}, la interfície s'articula al voltant de tres àrees sincronitzades entre si:

- **Barra d'activitat (esquerra):** concentra set taulers especialitzats —**Llibres** (gestió de projectes, presets de mostra i importació de fitxers `.postext`, `.docx` i `.idml`), **Capítols** (estructura i reordenació), **Text** (editor Markdown amb barra d'eines, cerca global i desfer per capítol), **Disseny** (més de cinc-cents paràmetres agrupats i filtrables), **Recursos** (figures, taules, zones segures i fonts), **Revisió** (auditoria contínua amb salt directe a cada avís) i **Exportar** (descàrrega de sortides i enllaços compartibles)—.
- **Editor sincronitzat (centre-esquerra):** ressalta la sintaxi de Postext, indica el capítol actiu i recorda el cursor a cada fitxer. Un clic sobre qualsevol línia de la vista prèvia situa immediatament el cursor de l'editor en aquella frase exacta.
- **Visor amb sis pestanyes (dreta):** permet alternar en un clic entre **Canvas**, **PDF**, **Folio 3D**, **HTML**, **EPUB 3** i **SCORM** sense abandonar el capítol que estàs editant.

El Sandbox ofereix a més dos modes de treball complementaris sobre el visor: el mode **Contingut** (editar paraules, xifres i referències) i el mode **Disseny** (prémer directament un títol, una capçalera, un requadre o un marc de pàgina composta per obrir-ne els ajustos o arrossegar la seva geometria en mil·límetres). També funciona en mòbils i tauletes mitjançant taulers lliscants per revisar esborranys des de qualsevol lloc.

:::callout{type="concept" title="Un component incrustable al teu propi web" placement="top"}
:index{term="postext-sandbox (React)"}El Sandbox no és un lloc tancat: es publica com el paquet React `postext-sandbox`, de manera que qualsevol plataforma editorial, portal educatiu o CMS pot incrustar l'editor complet amb els seus propis estils, idiomes i presets sense dependre de servidors externs.
:::

## Quatre sortides digitals des d'un únic arbre (VDT)

El gran maldecap de l'edició multicanal consisteix a mantenir sincronitzades la versió impresa, la versió web i el llibre electrònic. En Postext aquest problema desapareix perquè tots els renderitzadors llegeixen el mateix Arbre Virtual del Document (VDT), com sintetitza :ref{id="output-targets"}.

### Canvas: edició instantània en viu

:index{term="Canvas (renderitzador)"}El renderitzador de **Canvas** dibuixa cada pàgina directament sobre el llenç del navegador fent servir les coordenades reals del VDT. Admet zoom fins al 400 %, visualització en plecs enfrontats, superposició de la retícula de línia de base, marques de tall i previsualització de tintes especials. És el mateix renderitzador que alimenta les textures nítides de la vista 3D Folio i que genera imatges JPEG o PNG des d'scripts.

### HTML: lectura web sense friccions

:index{term="HTML (renderitzador)"}El renderitzador **HTML** converteix el VDT en marcatge semàntic net —encapsulat en *Shadow DOM* quan s'incrusta en una aplicació— amb dos modes de lectura: **vista fidel a la pàgina** (reprodueix les columnes i la composició original) i **lectura contínua adaptable** (ideal per a telèfons, amb control de mida de lletra i tema clar o fosc). En HTML els vídeos es reprodueixen directament, els enllaços són clicables sense generar codis QR impresos i els exercicis permeten respondre i autocorregir-se en viu.

### PDF accessible (PDF/UA) i formularis interactius

El paquet `postext-pdf` construeix el fitxer **PDF** directament a partir de les mètriques reals del VDT —sense passar mai per la funció «Imprimir a PDF» del navegador—. Això garanteix control absolut sobre fonts incrustades (amb subconjunts automàtics WOFF2/TrueType/OpenType per mantenir fitxers lleugers), vectors SVG natius, enllaços interns a l'índex, marcadors de navegació i precisió submil·limètrica.

A més, tot PDF generat per Postext neix **accessible per defecte (PDF/UA-1)**:index{term="PDF!accessible (PDF/UA)"} inclou un arbre complet d'etiquetes estructurals (`H1`–`H6`, `P`, `L`, `Table`, `Figure`), ordre de lectura real, idioma del document, textos alternatius en imatges i fórmules, i marca les capçaleres repetides i els punts guia com a artefactes perquè un lector de pantalla no interrompi mai la lectura en veu alta.

Quan el document és una fitxa administrativa, un examen o un qüestionari, els xips interactius amb atribut `field` es converteixen en **camps emplenables natius del PDF** (text, números, caselles de verificació, llistes desplegables i camps calculats que sumen o fan mitjanes automàticament), dibuixats exactament amb la tipografia i l'estil del llibre.

### EPUB 3: maquetació fixa i llibre fluid

El paquet `postext-epub` exporta fitxers **EPUB 3**:index{term="EPUB 3"} vàlids i verificats en dues modalitats complementàries que compara :ref{id="epub-renditions"}:

- :index{term="EPUB 3!maquetació fixa"}**Maquetació fixa (*Fixed Layout*):** conserva cada pàgina, columna, figura, plec i retolació de còmic tal com surt en paper. És l'opció natural per a manuals il·lustrats, llibres de text amb pàgines compostes, revistes, àlbums infantils i còmics (amb lectura guiada vinyeta a vinyeta).
- :index{term="EPUB 3!llibre fluid"}**Llibre fluid (*Reflowable*):** recompon l'estructura semàntica perquè el lector triï mida de lletra, família tipogràfica, marges i mode nocturn en qualsevol dispositiu de tinta electrònica, preservant notes emergents, taules, matemàtiques, índex interactiu i exercicis responibles.

:::callout{type="try"}
A la barra superior del Sandbox, prem **EPUB 3** per inspeccionar aquesta mateixa guia alternant entre el mode *Maquetació fixa* i *Fluid*. Després obre **Exportar** i observa que pots descarregar qualsevol de les sortides —inclòs el fitxer obert `.postext`— en un únic clic.
:::

## Formularis interactius i camps calculats al PDF

:index{term="formularis al PDF"}En manuals tècnics, quaderns de laboratori, fitxes administratives o exàmens, un llibre imprès sovint necessita espais que el lector pugui emplenar directament a l'ordinador. En Postext no cal obrir Acrobat a posteriori per dibuixar caixetins a mà: qualsevol marca `:chip` amb atribut `field` es transforma en un camp AcroForm natiu del PDF.

```markdown {title="formulari.md"}
Nom: :chip[ ]{field="nom"}
Unitats: :chip[0]{field="uds"}
Preu: :chip[12]{field="preu"}
Total: :chip[0]{calc="uds*preu"}
```

Els camps admeten text lliure, números, caselles de verificació, selectors d'opcions i fórmules automàtiques (`sum`, `avg`, `min`, `max` o expressions aritmètiques) que es recalculen soles a Acrobat, Firefox i la majoria de visors moderns, dibuixats amb la mateixa família tipogràfica i paleta del llibre.

## Accessibilitat real sense esforç extra

:index{term="accessibilitat (EAA)"}Complir la normativa europea d'accessibilitat (EAA) i l'estàndard **PDF/UA-1** sol costar hores d'etiquetatge manual després d'exportar des d'eines clàssiques. En Postext l'accessibilitat neix directament del model semàntic del document:

- Cada nivell de títol genera la seva etiqueta `H1`–`H6` i la seva entrada a l'arbre de marcadors del PDF.
- Les llistes, taules amb capçaleres, notes al peu, citacions i figures porten les seves etiquetes estructurals i el seu text alternatiu (`altText`).
- Les fórmules matemàtiques i partitures musicals inclouen descripcions llegibles, mentre que les capçaleres repetides, els folis i els punts guia de l'índex es declaren com a artefactes per no interrompre la lectura en veu alta.

A més, el tauler **Revisió** comprova l'idioma declarat del document, la jerarquia dels encapçalaments i el contrast WCAG abans d'exportar, evitant correccions manuals tardanes.

## Incrustar el Sandbox o el visor a la teva aplicació

Si desenvolupes una plataforma web —un CMS editorial, una eina de documentació o un portal educatiu—, pots incorporar tant el visor lleuger (`postext-viewer`) com l'editor complet (`postext-sandbox`) amb un únic component React:

```tsx {title="Editor.tsx"}
import { PostextSandbox }
  from 'postext-sandbox';

export function EditorLlibre() {
  return (
    <PostextSandbox
      locale="ca"
      initialMarkdown={capitol}
    />
  );
}
```

El component s'executa íntegrament al navegador de l'usuari, respecta l'idioma triat i permet injectar els teus propis presets corporatius, col·leccions de fonts i gestors de desat al teu servidor.

## Compartir esborranys i generar imatges per script

A més d'incrustar el Sandbox complet, l'ecosistema inclou eines lleugeres per a fluxos web quotidians:

- **Enllaços permanents i projectes compartits:** el Sandbox pot obrir directament un preset en una edició concreta mitjançant paràmetres d'URL (`#preset=el-meu-llibre&lang=ca`), facilitant que un editor enviï una prova revisable per correu en un sol enllaç.
- **Imatges de pàgina des d'scripts:** qualsevol entorn amb Node, Bun o Deno pot renderitzar cobertes, miniatures de catàleg o plecs de mostra en JPEG o PNG a la resolució que necessitis mitjançant `postext images` o cridant `renderPage()` sobre un canvas en servidor.

:::callout{type="concept" title="Mateixa geometria en pantalla, servidor i taller"}
Tant el visor web com l'script de servidor i l'exportador d'impremta consumeixen exactament el mateix VDT: una coberta generada al teu servidor coincideix al píxel amb la pàgina 1 del PDF final.
:::

## Validació prèvia abans de publicar a botigues

Els fitxers de `postext epub` inclouen manifest OPF 3.0, navegació XHTML, metadades d'accessibilitat i fonts incrustades vàlides per superar **EPUBCheck** a la primera en botigues digitals i biblioteques. Abans de lliurar l'edició final, convé obrir l'EPUB generat en almenys dos lectors diferents (tauleta i tinta electrònica) i comprovar al tauler **Revisió** que totes les figures porten text alternatiu i bon contrast.

Amb les sortides digitals resoltes des d'un únic càlcul, el capítol següent aborda el salt al paper físic: preimpressió PDF/X, tintes metàl·liques, encunys, cobertes amb llom automàtic i simulació fotorrealista a Folio 3D.
