:::part{number="I" title="Fonaments" palette="band=#2b4acb"}
1. Què és Postext i per què existeix
2. Com pensa el motor
3. Escriure en Markdown editorial
:::

# Què és Postext i per què existeix {#por-que lead="Durant cinc segles la impremta va perfeccionar l'art de compondre pàgines llegibles; el web, en canvi, va néixer per mostrar interfícies flexibles. Postext basteix el pont entre tots dos mons: converteix text en Markdown en llibres, revistes i manuals amb rigor editorial." summary="La diferència entre dissenyar un web i compondre un llibre, i com Postext la resol"}

Postext és un **motor de maquetació editorial de codi obert** que porta l'ofici clàssic de la tipografia al navegador i a la línia d'ordres. La seva premissa és directa i alliberadora: tu escrius el contingut en Markdown enriquit:index{term="Markdown enriquit"}, defineixes l'aspecte visual mitjançant un objecte de configuració:index{term="configuració"} i el motor calcula la geometria exacta de cada pàgina en unitats reals —mil·límetres i punts tipogràfics—.

A partir d'aquest únic càlcul, Postext genera quatre sortides coherents entre si: una vista prèvia interactiva en canvas, una edició en HTML per a lectura web, un PDF a punt per a impremta i un llibre electrònic EPUB 3. Allò que veus mentre edites a la pantalla coincideix línia per línia, salt per salt i marge per marge amb el que rebrà la impremta.

Aquest mateix manual n'és la millor demostració. Ningú no ha arrossegat manualment una figura fins a un racó ni ha teclejat els números de pàgina de l'índex. Les portadelles en cinc colors, les capitulars que obren cada capítol, les capçaleres vives, els diagrames vectorials, la tira de còmic, la partitura i els exercicis interactius surten d'un sol fitxer obert `.postext`.

:::callout{type="try" placement="top"}
Obre el tauler **Text** del Sandbox, selecciona aquest primer capítol i afegeix o esborra una frase d'aquest paràgraf. Observa com la pàgina es recompon en mil·lisegons, les columnes es tornen a igualar al peu i tots els números de l'índex s'actualitzen sense que hagis de tocar res.
:::

Si t'estimes més una vista ràpida abans d'entrar en matèria, :ref{id="postext-showreel"} resumeix en dos minuts com treballa el motor i què produeix. A la vista Folio 3D el vídeo es reprodueix sobre el mateix paper; en la versió impresa, n'hi ha prou d'escanejar el codi QR.

Tot allò que veuràs al llarg d'aquestes pàgines —des d'una novel·la senzilla fins a manuals tècnics, revistes, còmics o cursos interactius— respon sempre a aquesta mateixa disciplina: text net d'una banda, regles tipogràfiques declaratives de l'altra.

## Dos oficis diferents: dissenyar interfícies i compondre pàgines

:index{term="CSS i maquetació editorial"}El CSS modern és extraordinari per construir aplicacions web. Flexbox, Grid i les consultes de contenidor permeten crear taulers, formularis i dissenys que s'adapten amb fluïdesa a qualsevol pantalla. Tanmateix, dissenyar una aplicació i compondre un llibre són problemes de naturalesa diferent, com resumeix visualment :ref{id="web-vs-editorial"}.

En una interfície web, la finestra mana: el lector desplaça el contingut sense principi ni final fixos i cada component respon de manera local al seu contenidor. En una publicació editorial, en canvi, **la pàgina té límits físics**. Cada full posseeix un format tancat, uns marges que respecten el llom i el tall, i una seqüència de columnes on text, imatges i notes han de conviure sense destorbar-se.

:::callout{type="concept" title="La regla d'or de la maquetació editorial"}
En un llibre, cap decisió no és local. Moure una figura tres línies avall altera l'equilibri de la columna, desplaça una nota al peu, canvia el salt de pàgina i actualitza l'índex analític vint fulls més enrere.
:::

Quan intentem maquetar llibres, manuals o informes extensos únicament amb CSS, ensopeguem amb mancances estructurals que :ref{id="feature-comparison"} sintetitza punt per punt:

1. **Columnes equilibrades que coneixen el seu contingut.** El repartiment en columnes de CSS distribueix línies sense entendre si hi ha un títol orfe, una figura flotant esperant buit o un marge superior que es podria absorbir perquè totes dues columnes acabin al mateix nivell.
2. **Tall de línies per paràgraf sencer.** El navegador talla cada línia de manera voraç: omple la primera i passa a la següent sense mirar enrere. Un tipògraf professional avalua el paràgraf sencer per repartir l'espai de manera homogènia i evitar rius blancs.
3. **Control real d'òrfenes, vídues i línies curtes.** Deixar la primera o l'última línia d'un paràgraf aïllada en un salt de columna trenca la lectura, i deixar una paraula diminuta sola a l'última línia (una *línia curta* o *runt*) enlletgeix el tancament del paràgraf.
4. **Retícula de línia de base compartida.** En qualsevol publicació ben editada, les línies de la columna esquerra i la dreta descansen exactament a la mateixa alçada, de manera que les pàgines es miren en harmonia a través del carrer i del paper.
5. **Aparell editorial complet.** Capçaleres vives que canvien a cada capítol, folis en numeració romana o aràbiga, capítols que obren sempre en pàgina parell o senar, notes ancorades a la columna que les cita i índexs automàtics amb folis exactes. Així, fins i tot quan afegeixes un capítol sencer al començament del llibre, tota l'estructura de folis, capçaleres i índexs es reajusta a l'instant sense perdre coherència ni obligar-te a repaginar a mà.

:::callout{type="quote" placement="top"}
_La maquetació editorial és un problema d'equilibri global. Al navegador se li va donar un llenguatge excel·lent per descriure caixes, però mai el motor per equilibrar un llibre sencer._
:::

## Quin problema resol enfront de les eines clàssiques

:index{term="InDesign (.idml)"}És natural preguntar-se per què no fer servir simplement un processador de text, Adobe InDesign o LaTeX. Cadascuna d'aquestes eines compleix molt bé la seva funció, però va néixer en una època diferent i sota supòsits aliens al web modern, com compara :ref{id="tools-comparison"}.

- **Els processadors de text** permeten redactar amb facilitat, però el seu control tipogràfic és limitat i qualsevol canvi d'extensió en un capítol descol·loca figures, taules i salts de pàgina sense criteri estable.
- **Adobe InDesign** continua sent l'estàndard dels estudis d'autoedició, però exigeix treball manual pàgina a pàgina, depèn de fitxers propietaris d'escriptori i no es pot incrustar en una aplicació web ni automatitzar fàcilment des d'un flux de codi.
- **LaTeX** ofereix una composició matemàtica i acadèmica admirable, però la seva sintaxi resulta àrida per a autors no tècnics, el seu entorn de compilació viu fora del navegador i les seves plantilles visuals són difícils de personalitzar i compartir en equip.

Postext combina el millor de tots dos mons: incorpora les regles editorials que van fer grans TeX i l'autoedició professional, però ho fa com una **biblioteca lleugera en JavaScript i WebAssembly** que funciona al navegador, a Node, a Bun o des d'un únic executable de línia d'ordres.

## Cinc segles d'ofici dins d'un motor modern

Les normes que aplica Postext no són capricis tècnics: recullen segles d'experiència lectora. Sabem que l'ull humà llegeix amb més comoditat línies d'entre 45 i 75 caràcters —per això aquest manual fa servir dues columnes en lloc de línies que creuen els 170 mil·límetres de la pàgina—. Sabem també que el text justificat exigeix una textura grisa uniforme, sense esquerdes verticals, i que una il·lustració ha d'aparèixer sempre *després* de la frase que l'esmenta, mai abans.

Durant generacions, els caixistes aplicaven aquestes regles a mà al taller. El 1978, Donald Knuth va traslladar el tall òptim de paràgrafs al programari amb TeX. Postext recull aquell testimoni i estén aquesta automatització al llibre sencer: des de les cites i les taules partides entre pàgines fins als còmics, les partitures musicals, els exercicis educatius i la preimpressió professional en PDF/X.

## Com aprofitar aquesta guia i per a qui està escrita

Aquesta guia s'organitza en **cinc parts progressives** perquè puguis aprendre al teu ritme:

- **Part I · Fonaments** explica per què existeix Postext, com funciona la seva canonada interna i com escriure contingut amb el seu Markdown enriquit. En acabar el capítol 3 ja sabràs redactar documents complets.
- **Part II · L'ofici tipogràfic** recorre la composició d'allò petit a allò gran: línia i paràgraf, retícula i columnes, figures i requadres, i arquitectura de llibres multilingües.
- **Part III · Més enllà del text corrent** mostra amb exemples vius les pàgines compostes per plantilles, els còmics retolats pel motor, les partitures musicals i els exercicis corregibles.
- **Part IV · De la pantalla a la impremta** cobreix el Sandbox interactiu, les sortides digitals, la preimpressió professional, la vista 3D Folio i l'automatització amb CLI, Word, InDesign i agents d'IA.
- **Part V · Integració i desenvolupament** guia els equips d'enginyeria per incrustar `postext-viewer`, consultar geometria UTF-16, conservar àncores i marques després de revisions, editar a la pàgina i desplegar en Node i producció.

Si formes part d'una **editorial**, podràs mantenir un únic original per a impremta, web i EPUB. Si crees **cursos o documentació tècnica**, disposaràs de fórmules, codi, taules i exercicis sense barallar-te amb la paginació. Si ets **desenvolupador**, integraràs composició professional amb unes poques línies de codi. I si ets **dissenyador**, descriuràs l'estil una sola vegada i el veuràs complir-se amb fidelitat en centenars de pàgines.

:::callout{type="note" title="Què no pretén ser Postext"}
Postext no substitueix CSS per construir interfícies ni pretén ser un llenç de dibuix lliure on arrossegues cada caixa a mà. La seva força rau a separar amb claredat el **contingut** (que viu al Markdown) de la **forma** (que viu a la configuració), perquè qualsevol canvi es propagui sense esforç per tot el llibre.
:::

## Què necessites per començar avui mateix

No cal instal·lar cap programa pesant ni configurar un entorn de compilació per crear el teu primer llibre. Tens dues entrades immediates segons com prefereixis treballar:

- **Al navegador:** obre **postext.dev**, entra al Sandbox i comença a editar aquesta mateixa guia o crea un llibre en blanc des del tauler **Llibres**. Tot es desa localment al teu equip i pots exportar PDF, EPUB o `.postext` sense registrar-te.
- **Des del teu terminal:** instal·la l'executable únic `postext` (o fes servir `npx postext-cli`) per compilar carpetes de capítols Markdown en menys d'un segon, vigilar canvis en viu amb `--watch` o integrar la generació de llibres al teu repositori de Git.

A més, qualsevol projecte començat al navegador es baixa com a fitxer obert `.postext`, es versiona a Git al teu editor preferit i torna al Sandbox quan necessitis afinar el disseny.

## Què hauràs dominat en acabar aquest llibre

En tancar l'última pàgina sabràs redactar manuscrits nets en Markdown enriquit, triar una geometria de pàgina equilibrada, controlar flotants, taules, pàgines compostes, còmics i exercicis, i preparar fitxers a punt tant per a lectura digital (HTML i EPUB 3) com per a impremta professional en PDF/X.

Si a més integres Postext dins d'una aplicació web o un servidor, dominaràs el visor interactiu, la traducció entre rangs UTF-16 i píxels, les àncores resistents a revisions, l'edició directa en pàgina i els requisits de rendiment i seguretat.

Al capítol següent obrim el capó del motor per veure pas a pas com transforma text pla i configuració declarativa en un arbre geomètric determinista que alimenta amb idèntica precisió la pantalla, el web i la impremta.
