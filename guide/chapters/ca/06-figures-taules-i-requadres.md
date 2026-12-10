# Figures, taules, requadres i notes {#boxes lead="Un llibre viu no és només un riu de paràgrafs. Al voltant del text principal conviuen diagrames vectorials, taules que creuen pàgines, requadres amb identitat pròpia, marques en línia, notes al peu i un índex analític que recorda cada terme." summary="Flotants, zones segures, taules, vectors SVG, requadres, xips, notes i índex"}

Tot allò que acompanya el text corrent sense ser un paràgraf més —il·lustracions, fotografies, gràfics SVG, taules de dades i vídeos— rep en Postext el nom de **recurs**. Separar els recursos del text en Markdown té un avantatge immediat: pots definir una sola vegada la seva imatge, el text alternatiu, el peu i l'estil de col·locació, i deixar que el motor els numeri i els situï al millor buit disponible.

## Com floten les figures (sense perdre mai el fil)

:index{term="flotants"}Quan cites una il·lustració mitjançant `:ref{id="…"}` —com fem aquí amb :ref{id="float-placement-safezone"}—, el motor imprimeix automàticament l'etiqueta numerada (*Figura 6.1*) i cerca el primer buit vàlid **després** d'aquesta menció, seguint l'ordre estricte que il·lustra la mateixa figura: primer el peu de la mateixa columna, després el cap i el peu de la columna següent i, per a peces amples (`span: "page"`), el cap o el peu de la pàgina següent.

Quatre principis garanteixen que un flotant no confongui mai el lector:

- **Mai no apareix abans de la seva cita** ni s'encongeix de manera desproporcionada per entrar per força en un buit minúscul.
- **Manté el seu ordre dins de cada seqüència:** la Figura 6.2 no sortirà mai abans que la Figura 6.1, però una taula esperant lloc no bloca el pas a les figures.
- **No s'escapa del seu capítol:** les obertures de capítol i les portadelles de part actuen com a barreres fermes.
- **S'alinea amb la retícula de línia de base:** tant les bandes superiors com els peus de figures inferiors descansen en registre amb el text veí.

:index{term="ajust de contorn"}:index{term="zona segura (safeArea)"}:index{term="làmines (plate)"}Els camps de col·locació disponibles es resumeixen a :ref{id="placement-options"}. A més de flotar, una fotografia es pot declarar com a **làmina** (`plate: true` o `plate: "bleed"` per omplir la pàgina a sang sense capçaleres ni folis), pot fer que el text envolti la seva caixa o fins i tot la seva silueta retallada (`wrap: "contour"`), i pot definir una **zona segura** (`safeArea`): un rectangle protegit que permet al motor retallar uns mil·límetres de cel o vora per equilibrar una columna sense malmetre mai el motiu principal.

## Vectors nítids, taules partides i vídeos amb QR

:index{term="figures vectorials SVG"}Els diagrames **SVG** es dibuixen com a vectors natius en Canvas, HTML i PDF: corbes de Bézier, línies finíssimes, transparències i traçats de retall conserven nitidesa infinita en ampliar el PDF, com comproven :ref{id="vector-rosette"}, :ref{id="vector-chart"} i :ref{id="vector-clip"}. Encara millor: el text dins d'un SVG continua sent text real amb fonts incrustades, seleccionable i cercable al PDF, i traduïble en cada idioma del llibre sense reobrir un programa d'il·lustració. Per imprimir a una sola tinta, un ajust recoloreja tots els diagrames en tons d'un únic color segons la seva luminància.

:index{term="taules!capçalera repetida"}Les **taules** funcionen com a recursos estructurats amb capçaleres repetibles, cel·les combinades, alineacions i estils globals. Si una taula supera l'alçada de la pàgina, Postext la divideix automàticament entre pàgines repetint les files de capçalera, afegint *(cont.)* al peu, tancant cada tram amb un avís de *Continua* i evitant tallar mai pel mig de cel·les fusionades.

:index{term="vídeos amb QR"}Els **vídeos** es comporten com un recurs més amb numeració pròpia (*Vídeo 1.1*). A la vista HTML, en EPUB i sobre la mateixa pàgina 3D de Folio es reprodueixen directament; en imprimir en PDF, Postext compon el fotograma de portada amb una icona de reproducció i un codi QR que obre el vídeo des del paper.

## Requadres, imbricació i marques en la línia

Per destacar definicions, avisos, exercicis o aparts visuals, Postext ofereix `:::callout{type="…"}`:index{term="requadres"}. La configuració defineix estils reutilitzables —aquesta guia empra *Prova-ho*, *Idea clau*, *Al Markdown*, *Nota tècnica*, *Cita destacada*, *Apart* i *En xifres*— controlant el fons, el filet, la franja lateral o superior, les cantonades, la tipografia i si romanen en el flux o floten al peu de columna.

:index{term="requadres!imbricats"}Un requadre es pot fins i tot **imbricar dins d'un altre** per combinar contextos —per exemple, una instrucció pràctica dins d'una nota tècnica— o portar columnes equilibrades a l'interior amb `:::columns`:

:::callout{type="note" title="Dos requadres en un mateix bloc"}
Aquest requadre exterior és una *Nota tècnica* amb `keepTogether: true`, de manera que viatja junt amb el requadre interior com una unitat indivisible.

:::callout{type="try"}
Al tauler **Text**, localitza aquest bloc i esborra la línia `:::` que tanca el requadre interior. El tauler **Revisió** t'assenyalarà a l'instant el bloc sense tancar.
:::

Després del requadre interior, l'exterior reprèn el seu estil original sense perdre coherència.
:::

Quan un comentari no ha de tallar la lectura principal, n'hi ha prou d'afegir `placement="bottom"` o `"top"` perquè floti com una figura fins a la vora de la columna, tal com fa el requadre amb filet daurat que veus al peu.

:index{term="requadres!flotants"}:::callout{type="aside" placement="bottom" title="Requadre flotant amb marcador"}
Aquest estil *Apart* substitueix el fons sòlid per una columna estreta amb un punt i un filet daurat vertical (`marker`), i flota al peu de la columna sense tallar la frase que el precedeix.
:::

:index{term="xips i mostres (:chip)"}Dins d'una mateixa línia de text també disposes de microcomponents editorials: `:chip[Esc]` dibuixa una tecla :chip[Esc], `:chip[actiu]{style="state"}` mostra un estat :chip[actiu]{style="state"}, `:mark[paraula clau]` aplica un :mark[ressaltat subtil] i `:swatch{color="#1f7a6d"}` insereix una mostra de color :swatch{color="#1f7a6d"} en plena oració.

## Notes al peu i índex analític automàtic

Les **notes al peu**:index{term="notes al peu"} s'escriuen amb `[^id]` just després de la paraula anotada[^nota-exemple] i es defineixen a qualsevol lloc del capítol com a `[^id]: text`. Postext les numera automàticament en ordre de lectura —per capítol, en tot el llibre o reiniciant a cada pàgina—, les situa sota un filet curt al peu de la mateixa columna on neix la crida i garanteix que crida i nota no se separin mai en pàgines diferents.[^nota-equilibri] Si prefereixes reunir-les al final del capítol, n'hi ha prou de canviar `footnotes.placement` a `'chapterEnd'`.

[^nota-exemple]: Aquesta és una nota real al peu de columna, definida més avall al Markdown i numerada automàticament pel motor.

[^nota-equilibri]: En equilibrar columnes, Postext descompta l'alçada exacta de les notes al peu perquè la pàgina continuï acabant al mateix nivell.

Finalment, l'**índex analític**:index{term="índex analític"} s'alimenta de marques escrites just on expliques cada terme: `:index[terme]` imprimeix la paraula i la registra, mentre que `:index{term="PDF!accessible"}` crea una subentrada silenciosa sense alterar la frase. Al final del llibre, la directiva `:::index` ordena totes les entrades segons l'alfabet de l'idioma, agrupa intervals de pàgines consecutives i converteix cada foli en un enllaç clicable al PDF.

## Taules avançades i estils de recurs propis

Les taules de Postext admeten molt més que files de text senzill. Cada cel·la pot contenir Markdown en línia, paràgrafs múltiples, llistes curtes, color de fons propi —per exemple, per destacar totals o codis de color— i fins i tot una petita imatge o icona. L'estil global `tableStyle` controla tipografies, farciment de capçalera, separació interna i el traçat de filets (`grid`, `horizontal`, `outer` o `none`), i l'editor del Sandbox permet transposar files i columnes amb un sol clic.

A més de les seqüències predefinides (*Figura*, *Taula* i *Vídeo*), pots declarar tants **tipus de recurs propis**:index{term="recursos!tipus propis"} com necessiti la teva obra —*Mapa*, *Làmina*, *Gràfic*, *Document* o *Exemple*—. Cada tipus defineix el nom singular i plural, el prefix abreujat per a les cites (`Map.`), la plantilla de numeració (`{h1}.{n}` o correlativa en tot el llibre), l'estil de peu i la col·locació predeterminada.

## Requadres amb disseny propi i referències creuades

:index{term="requadres!amb disseny propi"}Quan un requadre necessita col·locar elements amb precisió gràfica —per exemple, una fitxa de personatge, una targeta amb dos valors enfrontats o un rètol sobre un traçat—, l'estil de requadre pot portar el seu propi **disseny (`design` + `setsContent: true`)**. En aquest disseny, els marcadors `{boxText}`, `{boxText.1}` i `{boxText.2}` llegeixen cada paràgraf del bloc `:::callout` i el dibuixen en la seva posició exacta sense moure ni una sola paraula del Markdown a la configuració.

Per guiar el lector dins d'obres extenses, combina les marques d'índex amb atributs avançats: `main` destaca en negreta la pàgina on es defineix un concepte, `range="start"` i `range="end"` marquen un passatge que abasta diverses pàgines (per exemple, *28–31*), i `see` o `seealso` generen automàticament remissions (*vegeu també…*). Així l'índex analític creix de manera orgànica al ritme del manuscrit.

:::callout{type="concept" title="Una sola font per a notes, peus i índex"}
Res no es desincronitza en reescriure un capítol: si mous una secció del capítol 6 al capítol 3, Postext renumera les figures, trasllada les notes al peu i recalcula cada entrada de l'índex analític en la mateixa passada.
:::

## Peus, crèdits, text alternatiu i màsters PDF

El peu d'una figura o taula és molt més que una línia solta sota el requadre. En Postext, `captionStyle` defineix la distància exacta respecte al recurs, l'estil del prefix (*Figura 6.1* en negreta i en color de part) i el format de la línia de **nota o crèdit** (`note`), pensada per indicar la font de dades, l'autoria d'una fotografia o la llicència Creative Commons en un cos menor i to neutre.

:index{term="màster PDF (pdfFile)"}Si ja disposes d'un diagrama complex en Adobe Illustrator o un plànol tècnic en PDF vectorial amb tintes CMYK o fonts especials, el pots adjuntar al recurs com a **màster d'impressió (`pdfFile`)**: a la vista prèvia web es mostra la seva versió lleugera en SVG o PNG, però en generar el PDF final Postext incrusta directament el màster vectorial original sense cap pèrdua. Alhora, el camp `altText` del mateix recurs alimenta l'etiqueta accessible tant al PDF/UA com a l'EPUB 3 i a la vista HTML, sense haver de mantenir descripcions duplicades.

## Bones pràctiques per a imatges i requadres en producció

Perquè els teus capítols il·lustrats es mantinguin lleugers, accessibles i equilibrats:

- **Tria l'amplada amb intenció:** reserva `span: "page"` per a diagrames panoràmics i taules amb moltes columnes, i fes servir `span: "column"` per a gràfics compactes o comparatives breus.
- **Declara `width` i `height` en mapes de bits:** conèixer la proporció exacta des del manifest permet reservar el buit sense salts abans de descodificar la imatge.
- **No sobrecarreguis els requadres:** un bon requadre destaca una idea en quatre a vuit línies; si creix més de mitja columna, valora activar `keepTogether: false` per permetre que es parteixi netament entre columnes deixant almenys dues línies a cada banda.
- **Revisa les col·locacions a vista de plec:** comprova que cap figura no quedi massa lluny de la seva menció i combina `position: "top"` en diagrames panoràmics per ancorar l'equilibri visual de cada doble pàgina.

:::callout{type="try"}
Prem sobre el peu de qualsevol dels tres diagrames vectorials d'aquest capítol al Canvas del Sandbox, canvia la seva col·locació al tauler **Recursos** d'`auto` a `top` i observa com la pàgina es reequilibra al moment.
:::

Amb figures, taules, requadres, notes i índex treballant coordinats des d'una sola font, el pas següent consisteix a escalar aquestes regles a llibres sencers en diversos idiomes i escriptures.
