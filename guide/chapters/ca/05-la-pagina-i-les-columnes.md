# La pàgina, la retícula i les columnes {#columns lead="Si la línia és el pols d'un llibre, la pàgina n'és l'arquitectura. Marges generosos, una mesura còmoda, una retícula de línia de base compartida i columnes que acaben al mateix nivell transformen un document corrent en una obra amb presència." summary="Geometria del plec, mesura i interlineat, columnes, retícula i equilibri"}

Abans fins i tot de llegir la primera paraula, el lector percep la proporció d'una pàgina oberta. Un marge interior massa estret obliga a forçar el llom per llegir les línies properes al centre; un marge exterior pobre deixa els polzes tapant el text; unes columnes descompensades transmeten sensació d'esborrany. En Postext, tota aquesta arquitectura es declara una sola vegada amb mesures físiques exactes.

:index{term="espai entre columnes (gutter)"}:index{term="sang (bleed)"}La :ref{id="page-geometry-spread"} reuneix en un mateix pla tots els elements geomètrics d'un plec enfrontat: la línia de **tall** (*trim*), la **sang** de 3 mil·límetres que garanteix que les bandes de color arribin sense fils blancs fins a la vora guillotina, els **marges en mirall**, les **capçaleres vives**, el **carrer** o espai entre columnes i la **retícula de línia de base** que lliga tot el conjunt amb precisió mil·limètrica al llarg de tot el plec obert sense perdre la proporció.

## Geometria de la pàgina i formats habituals

:index{term="marges en mirall"}Un llibre en Postext pot fer servir qualsevol de les mides estàndard de la indústria editorial —recollides a :ref{id="preset-sizes"}— o dimensions personalitzades en mil·límetres, polzades o punts. En activar `margins.mirror: true`, els marges esquerre i dret s'interpreten com a **interior (llom)** i **exterior (tall)** i s'intercanvien automàticament entre pàgina parell (vers) i senar (recte).

:index{term="formats de pàgina"}Els folis també obeeixen la lògica del llibre: pots fer servir números aràbigs, romans en minúscula (`i, ii, iii`) per als preliminars o reiniciar la numeració quan comença el capítol 1, mentre el visor distingeix sempre el número imprès a la pàgina de la seva posició física dins del plec. Aquesta separació entre foli lògic i full físic evita errors en preparar plecs de coberta, índexs analítics o quaderns especials, i manté sincronitzades totes les referències creuades de l'obra.

## Mesura, cos i interlineat: el triangle clau

:index{term="mesura i interlineat"}En tipografia hi ha tres números inseparables: el **cos** de la lletra, l'**interlineat** (distància entre dues línies de base consecutives) i la **mesura** (amplada útil de la columna). Si augmentes la mesura, l'ull necessita més interlineat per trobar sense perdre's el principi de la línia següent.

Aquesta mateixa guia utilitza una pàgina de 210 × 280 mil·límetres amb marges de 20 mil·límetres a cada costat, cosa que deixa una caixa de text de 170 mil·límetres. Composta a una sola columna, cada línia superaria els 115 caràcters i resultaria esgotadora. En dividir-la en dues columnes amb un espai entre columnes de 7,5 mil·límetres, cada columna fa 81,25 mil·límetres i allotja entre 50 i 62 caràcters per línia en Lora de 9,5 punts sobre 15,6 punts d'interlineat: just al centre de la zona de màxima comoditat lectora.

:::callout{type="concept" title="La regla pràctica de la mesura"}
Apunta sempre a **45–75 caràcters per línia** (espais inclosos) i a un interlineat d'entre **1,35 i 1,5 vegades el cos**. Si el teu format és ample (A4, revista o 21 × 28 cm), passa a dues columnes o a columna i mitja en lloc d'estirar les línies de vora a vora.
:::

## Tres estructures de columna per a cada gènere

Postext ofereix tres configuracions de columna llestes per adaptar-se a qualsevol gènere editorial, mostrades a :ref{id="column-structures"}:

1. **Una columna (`single`):** ideal per a novel·les, assajos, biografies i formats de butxaca o 15 × 23 cm, on la lectura lineal agraeix un bloc net i assossegat.
2. **Dues columnes (`double`):** l'estàndard de revistes, manuals tècnics, catàlegs i guies il·lustrades de format gran; permet combinar ritme àgil amb taules, figures i requadres d'una o dues columnes.
3. :index{term="columna i mitja"}**Columna i mitja (`one-and-a-half`):** una columna principal àmplia al costat del llom i una columna lateral estreta al marge exterior reservada per a figures, definicions, notes o icones. És el format predilecte dels llibres de text moderns i manuals científics.

Entre columnes pots configurar l'amplada del carrer (`gutterWidth`) i, si l'estil ho demana, traçar un filet vertical divisori que s'interromp netament davant de bandes, figures o títols de pàgina completa.

## Títols amb jerarquia i sense talls desafortunats

Els títols de nivells `#` a `######` articulen la lectura i estructuren l'índex. En Postext, cada nivell defineix la seva font, mida, pes, color, plantilla de numeració (`{1}.{2}` per a numeració decimal o buida si prefereixes títols nets com els d'aquesta guia) i si ha d'obrir pàgina nova respectant paritat parell o senar.

:index{term="capitulars (dropCap)"}Per defecte, `headings.keepWithNext: true` garanteix que un epígraf no quedi mai orfe al peu d'una columna sense almenys dues línies del paràgraf que introdueix. A més, un nivell 1 pot portar **lletra capitular automàtica** (`dropCap`) sobre el seu primer paràgraf —exactament com la inicial en Fraunces i les tres paraules en versaletes que obren cada capítol d'aquest manual— i un disseny complet d'obertura amb banda a sang.

## La retícula de línia de base: harmonia invisible

Si obres un bon llibre a contrallum, observaràs que les línies de l'anvers coincideixen exactament amb les del revers, i que en una doble pàgina les línies de la columna esquerra i la dreta estan perfectament anivellades. Aquest efecte s'aconsegueix gràcies a la **retícula de línia de base**:index{term="retícula de línia de base"}.

En Postext, el ritme vertical neix de l'interlineat del cos (15,6 punts en aquesta guia). Quan un element d'alçada diferent —un títol en Bricolage Grotesque, un requadre, una llista o una fórmula matemàtica— interromp aquest pols, el motor ajusta l'espai posterior en la fracció exacta necessària perquè la línia següent de text corrent torni a encaixar a la retícula, com mostra :ref{id="baseline-and-balance"}.

## Columnes que acaben al mateix nivell

Res no delata abans una maquetació automàtica mediocre que una pàgina on la columna esquerra arriba fins al marge inferior i la dreta es queda tres línies més curta. Per evitar-ho, Postext aplica un **equilibrat de columnes en tres nivells de prioritat**:index{term="equilibrat de columnes"}:

1. **Aire sobre els títols:** afegeix o absorbeix fins a una línia de retícula per sobre dels epígrafs interns abans de tocar el text.
2. **Espai entre blocs:** reparteix discretament petits increments d'aire abans i després de llistes, requadres o citacions.
3. **Ajust de densitat de paràgraf:** com a últim recurs en una pàgina sense títols ni requadres, demana al tallador Knuth–Plass que compongui un paràgraf una línia més llarg o més curt sense trencar la llegibilitat.

Al final d'un capítol es produeix l'ajust complementari: en lloc d'omplir la columna esquerra fins a baix i deixar la dreta gairebé buida, el motor reparteix equitativament les línies restants entre totes dues columnes perquè el capítol tanqui amb elegància i simetria.

## Bandes de pàgina completa i control de l'equilibri

:index{term="bandes de pàgina completa"}Un títol de nivell 1, una figura panoràmica, una taula ampla o un requadre fosc amb xifres clau poden abastar tota l'amplada de la caixa (`span: "page"`). Quan una banda creua la pàgina a mitja alçada, Postext equilibra les columnes que queden *per sobre* de la banda abans de continuar-la per sota, de manera que la lectura segueixi sempre un ordre clar d'esquerra a dreta sense confusió visual.

Si en algun projecte cerques un control estricte de les regles de maquetació —per exemple, prohibir que una llista es parteixi entre dues columnes o impedir que una figura viatgi dues pàgines més enllà—, pots configurar cada regla en mode `allow`, `warn` (avisa al tauler Revisió) o `avoid` (el motor cerca una alternativa vàlida automàticament).

:::callout{type="try"}
Obre el tauler **Disseny › Pàgina i columnes** i canvia temporalment el disseny de *Dues columnes* a *Una columna* o activa la superposició visual de la retícula a la barra superior del Canvas. Comprovaràs com cada línia del cos, fins i tot després d'epígrafs i requadres, cau clavada sobre les línies guia.
:::

## Quatre receptes provades de geometria editorial

Si comences un llibre nou i dubtes sobre quina mida de pàgina, marges i columnes triar, aquestes quatre combinacions clàssiques ofereixen un punt de partida sòlid i provat en impremta:

- **Novel·la o assaig literari (150 × 230 mm):** una columna assossegada, marges en mirall de 22 mm interior i 18 mm exterior, cos serif de 10,5 pt sobre 15 pt i sagnat de 4,5 mm.
- **Manual tècnic o guia visual (210 × 280 mm):** dues columnes amb espai entre columnes de 7,5 mm, marges de 20 mm als costats i cos de 9,5 pt sobre 15,6 pt d'interlineat, com aquesta guia.
- **Llibre de text o manual científic (190 × 260 mm):** *columna i mitja*, amb caixa principal de 110 mm al costat del llom i lateral de 42 mm a l'exterior per a definicions, icones, notes breus, gràfics i figures flotants.
- **Informe executiu o memòria (A4, 210 × 297 mm):** una columna àmplia amb marges de 28 mm o dues columnes amb carrer de 9 mm quan predominen taules comparatives, indicadors visuals, annexos estadístics, gràfics financers, notes al marge i sèries de dades tècniques.

## Paritat de pàgines i remats nets

:index{term="paritat de pàgines"}En un llibre imprès les pàgines viatgen enfrontades: **vers** (parell, esquerra) i **recte** (senar, dreta). Cada títol controla la seva regla `breakBefore.parity`:

- **`any`:** obre a la pàgina següent sense fulls de cortesia; útil en informes digitals.
- **`odd` o `even`:** fixa el costat d'obertura sense intercalar full en blanc si la pàgina següent ja coincideix.
- **`always-odd`:** obre cada part i capítol en pàgina senar deixant sempre una pàgina en blanc a l'esquerra —la regla clàssica d'aquesta guia—.

:::callout{type="concept" title="Dissenyar per plecs"}
Un lector gairebé mai no veu una pàgina aïllada: contempla dues pàgines alhora. Activa la vista de plecs enfrontats al Canvas i revisa sempre el pes visual conjunt de cada doble pàgina.
:::

## Expressar la geometria a la configuració

Declarar aquesta arquitectura a `config.page` requereix unes poques línies en mil·límetres reals:

```json {title="geometria.json"}
"page": {
  "width":  { "value": 210, "unit": "mm" },
  "height": { "value": 280, "unit": "mm" },
  "margins": { "mirror": true }
}
```

Combina-ho amb `layout` per provar-ho a **Folio 3D**.
