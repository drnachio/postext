# Fluxos professionals, automatització i comunitat {#tools lead="El Sandbox és només una porta d'entrada. Al voltant del motor conviuen un format de fitxer obert, una línia d'ordres veloç, passarel·les d'anada i tornada amb Word i InDesign, agents d'intel·ligència artificial i una comunitat oberta sota llicència MIT." summary="Fitxer .postext, CLI, Word i InDesign, WebMCP, skill postext-port i full de ruta"}

:index{term="WebMCP"}Quan un equip editorial o un estudi tècnic adopta Postext en producció, necessita integrar-lo en la seva rutina real: control de versions a Git, autors que lliuren esborranys en Word, dissenyadors que retoquen acabats a InDesign, servidors d'integració contínua que publiquen un PDF en cada *commit* i assistents d'IA capaços de migrar catàlegs sencers sense trencar les regles tipogràfiques.

## Un llibre sencer en un sol fitxer: `.postext`

El centre de tot l'ecosistema és el paquet **`.postext`**:index{term="format de fitxer (.postext)"}, l'estructura i les connexions del qual resumeix :ref{id="bundle-ecosystem"}. En realitat es tracta d'un fitxer ZIP obert, transparent i fàcil d'inspeccionar, compost per quatre peces ordenades:

- **`preset.json`:** el manifest que desa les metadades, la configuració compartida, les capes per idioma, les taules i la llista ordenada de capítols, recursos i fonts.
- **`chapters/<idioma>/*.md`:** els capítols en text pla Markdown, perfectes per revisar-los amb `git diff` i editar-los en paral·lel.
- **`resources/`:** diagrames vectorials SVG, fotografies d'alta resolució, pòsters de vídeo i màsters PDF d'impressió.
- **`fonts/` i `cover.md`:** les tipografies incrustades (`.woff2`, `.ttf` o `.otf`) i els textos de contracoberta i llom que alimenten la coberta d'impremta i la vista Folio 3D.

Un mateix fitxer `.postext` s'obre directament al Sandbox web, es compila des del terminal, es carrega des de codi amb `openBundle()` i es comparteix per correu o repositori sense enllaços trencats ni fonts perdudes.

## La línia d'ordres (`postext`) i el mode vigilància

:index{term="línia d'ordres (postext)"}Per automatitzar publicacions o treballar des del teu editor preferit (VS Code, Neovim, Cursor o Antigravity), Postext ofereix un **executable autònom multiplataforma** (`postext`, disponible també via `npx postext-cli`). No depèn de cap navegador instal·lat: executa el motor complet i genera imatges, PDF/X, EPUB 3, HTML, DOCX o IDML en segons.

:index{term="mode vigilància (--watch)"}La :ref{id="cli-commands"} reuneix les ordres essencials. Destaca especialment el mode **`--watch`**: manté carregats el motor i les fonts en memòria i, cada cop que deses un capítol o regeneres `preset.json`, recompon el llibre sencer en menys d'un segon i escriu els JPEG de les pàgines que estàs revisant junt amb tots els avisos de `check`, a punt per iterar amb agilitat sense canviar de finestra ni perdre la posició.

:::callout{type="syntax" title="Flux ràpid des del terminal"}
```bash
# 1. Audita avisos en tot el llibre
postext check llibre/ --locale ca

# 2. Maqueta en viu (pàgines 6 a 9)
postext build llibre/ --pages 6-9 \
  --images /tmp/p --watch

# 3. Exporta PDF/X i EPUB 3 fluid
postext pdf llibre/ --pdfx -o imp.pdf
postext epub llibre/ --reflow -o lb.epub
```
:::

## Convivència amb Word (`.docx`) i InDesign (`.idml`)

Ningú no migra una editorial de la nit al dia. Per això Postext dialoga en tots dos sentits amb els formats més habituals del sector:

- :index{term="Word (.docx)"}**Microsoft Word (`.docx`):** importa esborranys respectant títols, èmfasi, notes al peu, llistes, imatges i taules sense perdre l'estructura semàntica. En sentit invers, `postext docx` genera un document de Word amb estils reals i nets perquè un corrector treballi amb control de canvis i les seves correccions tornin després al projecte.
- :index{term="InDesign (.idml)"}**Adobe InDesign (`.idml`):** `postext idml` exporta el llibre complet amb les seves pàgines mestres, retícules, estils de paràgraf i caràcter, marcs enllaçats, imatges i fonts —podent conservar exactament els talls de línia de Postext (`--lines keep`) o deixar-los fluir al compositor d'InDesign (`--lines reflow`)—. I en direcció contrària, `postext import-idml` analitza un paquet d'InDesign i genera un inventari fidel d'estils, històries, tintes planes i recursos per planificar el pas net a Postext sense arrossegar marcs manuals.

Aquest pont bidireccional evita triar entre un món i un altre: el teu equip pot redactar i revisar en Markdown o Word, maquetar automàticament amb Postext i obrir l'`.idml` en un estudi només si un client demana retocs específics.

## Agents d'IA: WebMCP i el skill `postext-port`

:index{term="skill postext-port"}Postext està dissenyat des del seu origen per col·laborar amb agents d'intel·ligència artificial de dues maneres complementàries:

1. **WebMCP al Sandbox:** quan obres el Sandbox en un navegador compatible, l'editor exposa eines estructurades perquè un assistent pugui inspeccionar capítols, corregir avisos del tauler Revisió, ajustar paràmetres de disseny o comprovar pàgines compostes en temps real, sempre amb historial de desfer i confirmació abans de qualsevol acció destructiva.
2. **El skill `postext-port`:** un conjunt obert de guies i scripts que ensenya qualsevol agent a convertir un PDF, un fitxer de Word o un paquet d'InDesign en un projecte Postext net; els scripts `lint_project.py`, `composed_check.py` i `port_audit.py` revisen cada pàgina renderitzada davant l'original i garanteixen que cap text no acabi amagat a la configuració. El :ref{id="skill-tutorial"} mostra aquest flux treballant sobre un llibre real.

## Full de ruta, valors i llicència oberta

Postext avança en quatre grans fases resumides a :ref{id="development-phases"}. El nucli de composició, el format enriquit, el suport multilingüe en cinc escriptures, les pàgines compostes, els còmics, les partitures, els exercicis, la preimpressió PDF/X i la vista 3D Folio ja funcionen en producció. Allò que ve a continuació —notes marginals sincronitzades, text a banda i banda d'una figura central i edició col·laborativa— es dissenya i es debat obertament a **github.com/drnachio/postext**.

El projecte es regeix per tres principis clars: **fidelitat a l'ofici tipogràfic** abans que dreceres ràpides, **llegibilitat del format i del codi** perquè qualsevol llibre es continuï obrint d'aquí a vint anys, i **obertura total sota llicència MIT**, permetent usar, adaptar i integrar Postext lliurement en projectes personals, editorials comercials o plataformes educatives. Si vols contribuir-hi, pots obrir un *issue* amb un cas tipogràfic difícil, compartir un disseny o millorar aquesta mateixa guia.

## La teva llista de primers passos per crear avui el teu primer llibre

Si vols passar de la lectura a la pràctica en menys de deu minuts, segueix aquest recorregut provat:

1. **Obre el Sandbox a postext.dev** i crea un projecte nou o parteix d'aquesta guia per experimentar sense por (sempre pots restaurar l'original).
2. **Tria un disseny base** (*Novel·la*, *Manual* o *Revista*) i ajusta tres constants clau: mida de pàgina, nombre de columnes i la teva paleta de dos o tres colors.
3. **Escriu o importa un primer capítol** en Markdown enriquit (o arrossega un `.docx` existent) aplicant títols jeràrquics, una figura citada amb `:ref` i un requadre `:::callout`.
4. **Inspecciona el llibre complet en Canvas i Folio 3D:** revisa cada doble pàgina a vista de plec, comprova el tauler **Revisió** fins a deixar-lo en zero avisos i verifica contrast i resolució.
5. **Exporta i desa el teu `.postext`:** baixa el PDF a punt per a impremta, l'EPUB 3 i el paquet obert `.postext` per arxivar-lo a Git o compartir-lo amb el teu equip.

## On aporta més valor la comunitat

Postext creix gràcies a perfils molt diferents, i no cal escriure codi per contribuir-hi:

- **Tipògrafs i dissenyadors editorials:** compartint regles tradicionals d'altres idiomes, proves de llibres reals, presets de col·lecció i propostes per afinar l'equilibri de pàgines i taules.
- **Editors i docents:** documentant necessitats reals de llibres de text, còmics, partitures i cursos SCORM, o provant traduccions de la interfície, els exemples i la documentació oficial.
- **Desenvolupadors:** resolent *issues* etiquetats com a `good first issue`, millorant els adaptadors de Word/InDesign, aportant proves de regressió visual o creant integracions amb plataformes web i eines de publicació.

Cada aportació compta perquè el disseny tipogràfic viu als detalls reals: un signe de puntuació, una llengua nova o una col·lecció exigent revelen sempre millores útils per a tota la comunitat. Fins i tot compartir un petit fragment que reprodueix un cas extrem en un *issue* ajuda a reforçar la bateria de proves de regressió visual i beneficia milers de publicacions en tot tipus d'idiomes i formats editorials.

:::callout{type="concept" title="Un format pensat per durar dècades"}
Un llibre en Postext és text pla llegible per humans, JSON obert i imatges estàndard dins d'un ZIP sense xifratge ni dependències propietàries. Passi el que passi amb el programari d'aquí a vint anys, els teus llibres continuaran sent teus i els podràs obrir, llegir, versionar a Git i tornar a compondre sense dependre de ningú.
:::

## Recursos oficials per continuar aprofundint

- **Documentació i receptari:** **postext.dev/ca/docs** reuneix la referència completa de configuració, pàgines compostes, CJK/àrab, guies d'integració i desenes de receptes llestes per copiar als teus projectes.
- **Repositori i descàrregues:** a **github.com/drnachio/postext** trobaràs el codi font MIT, els executables de la línia d'ordres, les notes de cada versió i els fòrums de la comunitat.
- **Presets de mostra:** al tauler **Llibres** del Sandbox pots obrir novel·les clàssiques, manuals científics, revistes, còmics i llibres en àrab, xinès i japonès per estudiar la seva configuració real i reutilitzar qualsevol tècnica a les teves obres.
- **Guies de migració:** tant l'ordre `postext import-idml` com el skill `postext-port` inclouen exemples comentats pas a pas per traslladar col·leccions existents sense perdre la seva identitat editorial.

Amb això tens totes les peces per escriure, dissenyar, revisar i publicar el teu primer llibre amb criteri editorial. Obre el Sandbox, importa un esborrany existent o comença un capítol en blanc i deixa que el motor compongui el teu primer plec complet a l'instant.

I si el teu objectiu és anar un pas més enllà i incrustar pàgines vives, anotacions o edició directa dins de la teva aplicació web o servidor, la Part V et guia per l'API d'integració, el visor `postext-viewer`, la geometria UTF-16 i el desplegament segur en producció a qualsevol escala.
