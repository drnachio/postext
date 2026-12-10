:::part{number="II" title="L'ofici tipogràfic" palette="band=#8f6408"}
4. L'art de la línia i el paràgraf
5. La pàgina, la retícula i les columnes
6. Figures, taules, requadres i notes
7. Arquitectura del llibre i edicions multilingües
:::

# L'art de la línia i el paràgraf {#tipografia lead="Un paràgraf de qualitat editorial no es talla mai línia a línia. Postext avalua el bloc sencer alhora, pondera el ritme de l'espaiat, els guionets i les paraules soltes, i tria la combinació que ofereix la textura més serena per a l'ull." summary="Algorisme Knuth–Plass, partició de mots, escriptures del món, vídues, llistes i matemàtiques"}

:index{term="gris tipogràfic"}La diferència entre una pàgina que convida a llegir durant hores i una altra que fatiga al tercer paràgraf acostuma a amagar-se en una cosa que gairebé ningú no anomena conscientment: el **gris tipogràfic**. Si acluques els ulls davant d'un bon llibre imprès, cada columna presenta una taca grisa uniforme, sense esquerdes blanques serpentejant cap avall ni línies asfixiades al costat d'altres massa obertes.

Els navegadors i molts editors de text no aconsegueixen aquesta uniformitat perquè empren un algorisme **voraç**: omplen la primera línia amb tantes paraules com hi càpiguen, ajusten els espais d'aquella única línia i passen a la següent sense mirar mai enrere. Quan toca una paraula llarga al començament de la segona línia, la primera s'estira de cop i apareix un buit molest que trenca el ritme de lectura i resta serenitat a tota la columna.

## Com decideix Postext on tallar: Knuth–Plass

Per evitar aquests salts bruscos, Postext implementa l'algorisme de **Donald Knuth i Michael Plass**:index{term="Knuth–Plass, algorisme de"} (el mateix que fa llegendària la composició de TeX). En lloc de decidir una línia aïllada, el motor modela el paràgraf sencer com una cadena de tres elements bàsics, il·lustrats a :ref{id="knuth-plass-comparison"}:

- :index{term="caixes, gomes i penalitzacions"}**Caixes:** paraules, síl·labes o fórmules d'amplada fixa que no es poden encongir.
- **Gomes:** espais entre paraules amb una amplada natural i una elasticitat mesurada per estirar-se o comprimir-se amb suavitat segons la densitat de cada frase, evitant esquerdes blanques o línies excessivament atapeïdes.
- **Penalitzacions:** possibles punts de tall —com una síl·laba amb guionet— als quals s'assigna un cost numèric segons com de desitjables resultin.

Amb aquest mapa, el motor calcula quanta deformació pateix cada línia candidata, classifica la seva tensió en quatre graus (*atapeïda*, *normal*, *folgada* i *molt folgada*) i suma una penalització addicional si dos guionets coincideixen en línies seguides o si una línia molt folgada toca directament una de molt atapeïda. El cost global s'obté per programació dinàmica en microsegons i es tria el camí de menor demèrit total per a tot el paràgraf:

$$d = (1 + b + p)^2$$

De vegades, sacrificar un mil·límetre a la primera línia permet que les quatre següents respirin amb naturalitat i evita un riu blanc al centre de la columna. Aquesta visió de conjunt és impossible línia a línia i explica per què un paràgraf compost en Postext s'assembla immediatament al d'un llibre imprès professional.

:::callout{type="concept" title="Justificat o en bandera: tots dos s'optimitzen"}
Tot i que solem associar Knuth–Plass al text justificat, Postext també l'aplica al text alineat a l'esquerra (*en bandera*). En lloc de deixar línies llarguíssimes seguides d'altres de curtíssimes, el motor equilibra el contorn dret del paràgraf perquè la silueta resulti harmoniosa i còmoda de seguir.
:::

## Partició de mots i diccionaris lingüístics

En columnes estretes de 75 a 85 mil·límetres, justificar sense dividir paraules genera buits inevitables. Postext inclou els patrons de **partició de mots**:index{term="partició de mots"} de Liang en nou idiomes llestos per usar: català, castellà, anglès, francès, alemany, italià, portuguès, neerlandès i grec, a més de suport per al rus.

Cada idioma aplica les seves pròpies regles ortotipogràfiques: quants caràcters mínims han de quedar abans i després del guionet (`leftmin` i `rightmin`), el tractament normatiu de la *l·l* geminada en català (*col-lecció*), si les paraules en majúscules o curtes es poden dividir i quina penalització té cada guionet respecte a l'espaiat. Fins i tot pots indicar excepcions concretes en un diccionari propi del llibre —útil per a marques, topònims o terminologia mèdica— o marcar un passatge breu en un altre idioma amb `:lang[…]{lang="en"}` perquè es divideixi segons les normes d'aquella llengua sense canviar la resta del capítol.

## Òrfenes, vídues, línies curtes i normes de la casa

Més enllà de l'espaiat intern, hi ha petits defectes de final de paràgraf i de salt de columna que delaten una maquetació descuidada i fatiguen la vista. La :ref{id="widow-orphan-runt"} recull els tres clàssics que Postext prevé automàticament a cada salt de columna:

- :index{term="òrfenes i vídues"}**Línia òrfena:** la primera línia d'un paràgraf que queda abandonada al peu d'una columna mentre la resta del paràgraf passa a la següent.
- **Línia vídua:** l'última línia d'un paràgraf que cau sola al començament d'una columna nova.
- :index{term="línia curta (runt)"}**Línia curta (*runt*):** una sola paraula breu —o una resta de menys de vint caràcters— penjant al final d'un paràgraf. Quan passa, el motor reavalua el paràgraf sencer per veure si recollint lleugerament l'espaiat absorbeix aquella paraula o si convé baixar-li una companya des de la línia anterior sense alterar el gris tipogràfic.

A aquests controls s'hi sumen les anomenades *normes de la casa* de la tradició editorial: **escales de guionets** (evitar més de dues o tres línies consecutives acabades en guionet), **piles** (paraules idèntiques apilades al principi o al final de línies veïnes) i **espai mínim d'última línia** (evitar línies finals exageradament curtes). Pots configurar cada regla com a *permetre*, *avisar a Revisió* o *evitar activament*.

## Escriptures del món: xinès, japonès i àrab

La tipografia professional no s'acaba a l'alfabet llatí. Postext tracta el **xinès**, el **japonès** i l'**àrab** com a ciutadans de primera classe, aplicant les normes natives de cada tradició quan canvies `config.locale`:

- :index{term="furigana (ruby)"}:index{term="xinès i japonès (CJK)"}**Xinès i japonès (CJK):** en aquestes escriptures cada ideograma ocupa un quadrat uniforme (*em*), no hi ha espais entre paraules ni partició de mots amb guionets, i la puntuació segueix regles estrictes d'inici i final de línia (*kinsoku*), com mostra :ref{id="cjk-composition"}. La regió de l'idioma (`zh-Hans-CN`, `zh-Hant-TW`, `ja-JP`) ajusta automàticament la compressió de signes contigus (com l'estil *Kaiming*), la puntuació penjant al final de línia (*burasagari*), les anotacions *furigana* (`{kanji|lectura}`) i els signes d'èmfasi (*boten*). Amb `writingMode: "vertical-rl"`, el llibre sencer gira a composició vertical de dreta a esquerra i s'enquaderna per la vora dreta.
- :index{term="kashida (àrab)"}:index{term="àrab (dreta a esquerra)"}**Àrab i escriptures de dreta a esquerra:** en definir l'idioma àrab (`locale: "ar"`), el motor inverteix automàticament el flux de lectura, l'ordre de les columnes, els marges interiors i l'enquadernació. Com que les lletres àrabs s'enllacen entre si, mai no es tallen amb guionets ni s'espaien entre caràcters; en lloc d'això, el motor aplica justificació amb estirament cal·ligràfic (*kashida*), manté les vocalitzacions (*harakat*), substitueix la cursiva per negreta i respecta els blocs llatins incrustats segons l'algorisme bidireccional d'Unicode.

## Èmfasi, xifres, llistes i matemàtiques vectorials

Els detalls microtipogràfics completen la qualitat d'una línia:

- **Famílies reals i xifres:** la cursiva i la negreta fan servir sempre fonts autèntiques, mai inclinacions artificials. Pots triar xifres *elzevirianes* (de caixa baixa, ideals per a narrativa) o *tabulars* (alineades verticalment, imprescindibles en columnes de preus o informes).
- **Llistes ordenades i amb pics:** admeten fins a cinc nivells amb pic, numeració aràbiga, romana o alfabètica, sagnat francès alineat a la retícula i color enllaçat a la paleta del llibre.
- :index{term="matemàtiques (MathJax)"}**Matemàtiques de qualitat acadèmica:** les fórmules escrites en sintaxi LaTeX —com $e^{i\pi} + 1 = 0$ dins d'una frase— es componen amb **MathJax com a traçats vectorials purs** en Canvas, HTML, PDF i EPUB. Les equacions destacades s'assenten sobre la retícula de línia de base, admeten matrius, fraccions complexes i definicions per casos, i conserven el seu text accessible:

$$\sum_{n=1}^{\infty} \frac{1}{n^2} = \frac{\pi^2}{6} \qquad f(x) = \begin{cases} x^2 & \text{si } x \ge 0 \\ -x & \text{si } x < 0 \end{cases}$$

:::callout{type="try"}
Obre **Disseny › Tipografia** al Sandbox i desactiva temporalment *Tall òptim de línies* i *Evitar línies curtes*. Fixa't en com canvien a l'instant el ritme dels espais i els tancaments de paràgraf en aquesta pàgina; torna'ls a activar per veure com desapareixen els buits irregulars.
:::

## Poesia, tabuladors i sagnats amb criteri

No tots els textos es componen com a prosa contínua. Postext ofereix eines tipogràfiques específiques per a gèneres que requereixen alineació deliberada, precisió vertical o numeració marginal sense recórrer mai a files d'espais ni a salts manuals:

- :index{term="poesia i vers"}**Vers i poesia (`:::verse`):** conserva exactament cada salt de vers, els sagnats inicials escrits a l'original i les pauses entre estrofes. Amb `keepStanzas: true` evita partir estrofes curtes (com haikus o quartets) entre dues pàgines, i en poesia àrab clàssica alinea automàticament tots dos hemistiquis separats per `||`.
- :index{term="tabuladors (:tab)"}**Tabuladors reals (`:tab`):** menús, repartiments teatrals, llistes de preus, barems d'examen o formularis es resolen amb parades de tabulació a l'estil de paràgraf (`tabStops`), amb alineació esquerra, dreta, centrada o decimal i línies guia de punts o filets fins. Al PDF etiquetat, aquests punts guia es marquen com a artefactes perquè un lector de pantalla llegeixi directament «Capítol 4, pàgina 20».
- :index{term="números de línia"}**Números de línia al marge (`lineNumbers`):** en edicions crítiques, obres clàssiques, textos legals o antologies poètiques, el motor numera automàticament cada cinc línies al marge exterior sense haver d'escriure cap número dins del text.

## Microtipografia: ajustos recomanats per començar

Quan dissenyis una publicació nova des de zero en català, aquests cinc paràmetres de `bodyText` garanteixen un resultat editorial sòlid des del primer esborrany:

1. **Activa el tall òptim i la partició de mots en català:** activar el tall per paràgraf complet (`optimalLineBreaking`) junt amb la partició normativa (`hyphenation` en `ca`) elimina gairebé totes les línies fluixes, les paraules soltes i els rius blancs.
2. **Tria sagnat o separació, mai tots dos alhora:** en llibres i manuals, un sagnat de primera línia de 4 mm (`firstLineIndent`) sense espai extra entre paràgrafs manté la continuïtat del ritme vertical.
3. **Activa les proteccions de tancament de paràgraf:** les opcions `avoidWidows`, `avoidOrphans` i `avoidRunts` treballen coordinades dins del bucle de convergència sense exigir intervenció manual.
4. **Enllaça els colors d'èmfasi a la paleta:** mantén `boldColor` i `italicColor` en tinta principal (`ink`) i reserva el color de part (`band`) per a epígrafs, cites `:ref` i elements de navegació, evitant pàgines sobrecarregades.
5. **Comprova la textura a vista de plec:** allunya el zoom del Canvas al 50 % per observar el *gris tipogràfic* global sense distreure't llegint paraules soltes. Un bon paràgraf es reconeix de seguida per la uniformitat dels marges i l'absència de canals verticals.

:::callout{type="concept" title="La tipografia bona no crida"}
El millor elogi a un ajust tipogràfic és que ningú no el noti: el lector avança pàgina rere pàgina sense entrebancs visuals, mentre el motor vetlla en silenci per cada espai, guionet i tancament de paràgraf.
:::

Un cop dominada l'arquitectura interna de la línia i el paràgraf —del tall òptim Knuth–Plass a la partició de mots, les escriptures del món, les fórmules vectorials i el control automàtic d'òrfenes, vídues i línies curtes—, el pas natural consisteix a construir el recipient que els allotja: la pàgina, els marges en mirall, la retícula de línia de base i l'equilibri entre columnes, tema del capítol següent.
