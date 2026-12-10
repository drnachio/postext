# Còmics, partitures i exercicis interactius {#comics lead="A primera vista, un còmic, una partitura musical i un quadern d'exercicis semblen aliens a un motor de text. Tanmateix, tots tres comparteixen la mateixa essència: un contingut estructurat en text pla al qual Postext aplica regles precises de retolació, gravat i correcció." summary="Tires i pàgines de còmic, notació musical amb Verovio, dotze exercicis i SCORM"}

:index{term="Verovio (partitures)"}Un dels trets que distingeixen Postext de qualsevol altre motor editorial és que entén publicacions que combinen narrativa amb altres llenguatges visuals: la historieta, la música escrita i el material didàctic interactiu. En tots tres casos es manté intacta la disciplina del motor: les il·lustracions o estils viuen als recursos i a la configuració, mentre que el guió, les notes musicals i les preguntes amb les seves respostes viuen al Markdown del capítol.

## Còmics: vinyetes, bafarades i traducció sense retocs

En la producció tradicional de còmics, traduir una obra a un altre idioma obliga a esborrar manualment el text incrustat als dibuixos i tornar a retolar cada bafarada en un programa de disseny. Postext canvia del tot aquest flux:index{term="còmics"} partint d'**il·lustracions netes sense text**.

:index{term="tires de còmic (:::strip)"}Sobre cada dibuix es marquen una sola vegada la zona segura de retall, la posició de la boca de cada personatge que parla i les àrees de rostre que les bafarades han de respectar. Després, el guió s'escriu al capítol dins de `:::page` (per a una pàgina completa) o `:::strip` (per a una tira que flota dins d'un article), dividint la retícula amb una sintaxi compacta com `30 [30 | 20 | *] / *` i enumerant cada intervenció en una línia (`editor: …`, `sfx: …`).

El motor retola:index{term="retolació"} totes les bafarades a un cos uniforme, forma siluetes ovalades equilibrades, orienta el rabillo cap a la boca del parlant, uneix intervencions consecutives del mateix personatge en globus de doble lòbul i **no encongeix mai la lletra** per forçar un text llarg. En edicions àrabs o japoneses (manga), inverteix automàticament l'ordre de lectura de dreta a esquerra —i fins i tot retola en vertical— sense tocar una sola il·lustració.

La tira de :ref{id="guide-strip"} s'ha retolat en viu en compondre aquest capítol: les tres imatges no tenen paraules i els seus diàlegs són tres línies de Markdown.

:::strip{split="* | * | *" span=page placement=top caption="Tira retolada automàticament per Postext. Les tres il·lustracions sense text es comparteixen entre idiomes; les bafarades i l'onomatopeia neixen de tres línies al Markdown d'aquest capítol." type=figure id=guide-strip}
::panel{art=strip-proof}
editor: La traducció a l'alemany passa una línia a la pàgina 212!
::panel{art=strip-screen}
designer: Tranquil·la: ajustem el paràgraf, no la pàgina sencera.
::panel{art=strip-book}
sfx: PLAF!
:::

## Partitures musicals gravades des de text

La **notació musical**:index{term="notació musical"} també s'escriu directament al capítol mitjançant blocs delimitats, exactament igual que un fragment de codi. Postext admet quatre formats estàndard de la comunitat musical:

- **ABC:** compacte, llegible i rapidíssim de teclejar per a melodies, mètodes i cançoners.
- :index{term="notació musical!ABC i MusicXML"}**MusicXML:** el format d'intercanvi que exporten MuseScore, Dorico, Sibelius i Finale.
- **MEI:** l'estàndard acadèmic per a edicions crítiques i musicologia.
- **Humdrum:** molt estès en anàlisi harmònica i repertori coral.

Internament, Postext utilitza **Verovio** (el motor de gravat de la Music Encoding Initiative) per gravar la partitura a l'amplada exacta de la columna, partir obres llargues en sistemes que salten de columna i de pàgina sense tallar mai un pentagrama i exportar cada nota com a vector pur amb text alternatiu accessible. A més, el gravador musical es carrega sota demanda només quan el llibre conté partitures, de manera que una novel·la no paga mai aquest pes extra.

La melodia següent prové de sis línies de notació ABC escrites en aquest mateix fitxer:

```abc {alt="Melodia breu en sol major en compàs de tres per quatre"}
X:1
M:3/4
L:1/8
K:G
D2 | G2 B2 d2 | c2 A2 F2 | G4 B2 | A4 D2 | G2 B2 d2 | e2 c2 A2 | G6 |]
```

## Exercicis i quaderns: del paper a l'aula digital

:index{term="edició del professor"}:index{term="solucionaris"}Compondre manualment un llibre de text amb activitats és una de les tasques més propenses a errors: els buits han de mesurar igual per no delatar la solució, les opcions han de conservar l'estil de la col·lecció, el solucionari final ha de concordar amb cada enunciat i l'edició del professorat ha d'imprimir les respostes en tinta destacada.

En Postext, cada activitat s'escriu dins d'un bloc `:::exercise` … `:::`:index{term="exercicis"} en un Markdown que qualsevol docent comprèn a l'instant. Una llista de caselles (`- [ ]` / `- [x]`) crea una pregunta d'opció múltiple; les paraules entre dobles claudàtors (`[[resposta]]`) es converteixen en buits amb ratlla mesurada; les fletxes (`A -> B`) construeixen exercicis d'emparellar. La :ref{id="exercise-types"} resumeix les **dotze classes d'exercici** que admet el motor, incloses sopes de lletres, mots encreuats i operacions aritmètiques en columna generades automàticament.

Els tres blocs següents són exercicis reals sobre aquesta guia. En PDF surten a punt per respondre a llapis; a la vista HTML i en EPUB els pots contestar i comprovar l'encert a l'instant:

:::exercise{level=1}
Quin element es defineix sempre a la configuració de Postext i mai dins del Markdown d'un capítol?

- [ ] El text dels títols i paràgrafs
- [x] El color de la banda de cada part
- [ ] Quina figura esmenta una oració
:::

:::exercise{bank level=2}
Completa les frases amb el banc de paraules. Sobren dos termes:

1. Una figura flota al primer buit lliure rere la seva [[menció]].
2. L'algorisme Knuth–Plass avalua el paràgraf [[sencer]].
3. Una pàgina composta es basa en una [[plantilla]].

::bank[marge | columna]
:::

:::exercise{level=2}
Relaciona cada format de sortida amb el seu destí natural:

- PDF/X -> Impremta professional
- EPUB 3 -> Lector electrònic
- SCORM -> Plataforma educativa
:::

## Solucionaris, edició del professor i cursos SCORM

:index{term="exercicis!pistes i solucions"}Tot exercici corregible genera el seu **solucionari** (amb pistes `:::hint` i explicacions `:::solution`). Un sol ajust decideix on apareixen les respostes: ocultes, a sota, al final del capítol, en un capítol final `:::solutions` o superposades en color per produir una **edició del professor** sense duplicar fitxers.

En HTML i EPUB l'alumne respon en pantalla amb correcció immediata i suport per a lectors de pantalla. Per a plataformes com **Moodle**, la vista **SCORM**:index{term="SCORM"} empaqueta el llibre com a curs estàndard que registra pàgines vistes, qualificació i intents mantenint la maquetació impresa.

:::callout{type="try"}
Canvia a la vista **HTML** a la barra superior del Sandbox i respon als tres exercicis d'aquesta pàgina. Prem *Comprovar* per veure la correcció interactiva i torna després a **PDF** per comparar la versió imprimible.
:::

## Com s'escriu una tira de còmic al Markdown

Tot i que la tira de :ref{id="guide-strip"} sembla obra d'un retolista, el seu codi ocupa vuit línies: `split` reparteix l'amplada en tres vinyetes (`* | * | *`), `::panel` vincula cada dibuix sense text i cada parlant pren la seva àncora:

```markdown {title="tira-exemple.md"}
:::strip{split="* | * | *" span=page}
::panel{art=strip-proof}
editor: Passa una línia!
::panel{art=strip-screen}
designer: Ajustem el paràgraf.
::panel{art=strip-book}
sfx: PLAF!
:::
```

:index{term="còmics!bafarades i tipus"}Els tipus de bafarada es trien entre claus al costat del parlant —per exemple, `maya{whisper}:` per a xiuxiueig, `maya{thought}:` per a pensament, `maya{shout}:` per a crit o `caption:` per a un cartutx narratiu— sense tocar mai la geometria del panell ni la imatge original.

## Com s'escriuen exercicis amb pistes i solucions

Un bloc `:::exercise` admet nivell (`level=1..3`), icones d'activitat, banc de paraules `::bank[…]` i blocs opcionals `:::hint` (pista en pantalla) i `:::solution` (explicació per al solucionari):

```markdown {title="exercici-exemple.md"}
:::exercise{level=2}
Completa: un paràgraf es talla [[sencer]].

:::hint
Recorda com treballa Knuth–Plass.
:::

:::solution
Knuth–Plass avalua totes les línies
del paràgraf abans de fixar els talls.
:::
:::
```

## Publicar un llibre educatiu com a curs a Moodle

Per a equips docents i editorials escolars, el salt del paper a l'aula virtual sol implicar maquetar dues vegades el mateix temari. Amb l'exportació **SCORM** de Postext, el paquet generat conserva intacta l'estètica del llibre —tipografies, figures vectorials, fórmules matemàtiques, partitures i pàgines compostes— mentre afegeix seguiment estàndard SCORM 1.2 / 2004: progrés de pàgines visitades, qualificació ponderada dels exercicis, control de reintents i retroacció accessible per teclat i lector de pantalla.

:::callout{type="concept" title="Un sol manuscrit, quatre productes editorials"}
A partir d'un únic quadern en Markdown pots lliurar alhora el **llibre imprès de l'alumne**, l'**edició impresa del professorat** amb solucions en color, l'**EPUB 3 interactiu** i el **curs SCORM** per a l'aula virtual.
:::

## Personalitzar estils de còmic, música i exercicis

Cadascun d'aquests tres formats especials hereta la personalitat visual de la teva publicació mitjançant el seu bloc de configuració dedicat, sense haver de tocar cap capítol:

- **En còmics (`comics`):** defineixes la font i el cos únics de retolació (`lettering`), els estils de bafarada (diàleg, pensament, xiuxiueig, crit i onomatopeia `sfx`), el gruix dels carrers entre vinyetes i la direcció artística (`artDirection: "rtl"` per a manga).
- **En música (`scoreStyle`):** tries la font de gravat musical (Bravura, Leland o Petaluma), la mida del pentagrama en mil·límetres, la numeració de compassos, els marges de clau i l'espaiat entre sistemes.
- **En exercicis (`exerciseStyles`):** personalitzes la insígnia numerada (quadrada, arrodonida o circular en el color de la part), les marques d'opció múltiple (cercles, caselles o lletres), el gruix de les ratlles de buit, els símbols de dificultat i la caixa del banc de paraules.

Així, un llibre d'idiomes, un mètode de solfeig o una col·lecció de novel·la gràfica mantenen la mateixa coherència estètica que la resta del catàleg editorial, sense sacrificar l'automatització de la numeració, els solucionaris ni les sortides digitals.

## Lectura guiada en EPUB i importació musical

:index{term="còmics!lectura guiada EPUB"}En exportar un còmic a EPUB 3 fix, Postext aprofita les coordenades de cada vinyeta per generar **lectura guiada (*Guided View*)**: en pantalles petites el lector avança vinyeta a vinyeta en l'ordre correcte (occidental o manga) sense fer zoom manual, amb transicions netes fins i tot en pàgines amb retícules irregulars o vinyetes a sang.

De manera semblant, les partitures creades a MuseScore, Dorico o Sibelius s'incorporen com a recursos `score` en MusicXML o MEI, se citen amb `:ref{id="…"}` i es numeren amb peu propi, text alternatiu accessible i salt de sistemes automàtic entre columnes i pàgines.

Amb les pàgines compostes, els còmics, la notació musical i els exercicis interactius dominats, la Part IV t'acompanya pas a pas des de l'entorn del Sandbox fins a les sortides digitals, la preimpressió professional en PDF/X i la producció automatitzada.
