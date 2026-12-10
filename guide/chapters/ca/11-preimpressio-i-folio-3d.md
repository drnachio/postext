# Preimpressió, acabats i el llibre en 3D {#press lead="Una impremta fa preguntes molt diferents de les d'una pantalla: si les imatges tenen prou resolució, si el negre del text s'imprimeix en una sola planxa, si hi ha tintes metàl·liques o encunys i quant mesura el llom real. Postext ho resol tot i et deixa sostenir el llibre en 3D abans d'imprimir un sol full." summary="Revisió, contrast, color CMYK/ICC, tintes planes, encunys, coberta, PDF/X i Folio 3D"}

:index{term="tintes planes (PANTONE)"}Entre un fitxer que llueix bé al monitor i un plec a punt per entrar a màquina hi intervenen detalls tècnics crítics. Un text negre compost en quatre tintes (CMYK) produeix halos borrosos al mínim desajust de registre; una fotografia a 90 punts per polzada es veu acceptable en pantalla però empastada sobre paper estucat; una banda sense sang deixa un fil blanc molest quan la guillotina talla el llibre. Postext incorpora totes les comprovacions i eines de **preimpressió professional** directament al motor i al Sandbox.

En aquest capítol recorrem aquest últim tram cap al taller: des de les auditories automàtiques d'integritat i contrast fins a la conversió de color amb perfils ICC, les tintes planes metàl·liques, els encunys, el càlcul automàtic del llom i la inspecció física de l'exemplar a Folio 3D abans d'aprovar el tiratge definitiu a impremta.

## Revisió contínua, contrast i preflight

:index{term="Revisió i preflight"}Mentre edites, el tauler **Revisió** (i l'ordre `postext check` al terminal) analitza el llibre sencer en segon pla i agrupa tres famílies de controls:

- **Integritat i maquetació:** detecta referències `:ref` trencades, fonts a les quals manca algun caràcter del text, desbordaments en marcs de pàgines compostes, salts de nivell en títols, línies excessivament fluixes i text editorial colat accidentalment a la configuració.
- :index{term="contrast WCAG"}**Accessibilitat i contrast WCAG:** calcula la relació de contrast de cada parella de text i fons —en cos, epígrafs, requadres, taules i codi—, distingeix el mínim AA del nivell AAA per a text petit i avisa si un traç fi sobre un fons acolorit compromet la llegibilitat.
- **Preflight d'impremta:** abans d'exportar el PDF final comprova que totes les fotografies arribin a la resolució mínima en la seva mida impresa (per defecte 300 ppp; avís sota 150 ppp), que cap imatge no quedi en espai RGB sense convertir quan el destí és CMYK, que les bandes a sang sobresurtin almenys 3 mil·límetres del tall i que no existeixin línies capil·lars massa primes per a la planxa.

## Color CMYK, tintes planes i acabats especials

:index{term="negre pur (K100)"}:index{term="PDF!PDF/X-1a i PDF/X-4"}:index{term="color CMYK i perfils ICC"}Els colors que dissenyem en pantalla es descriuen en RGB, però una impremta òfset o digital treballa amb tintes físiques. Postext converteix el llibre mitjançant perfils **ICC reals** (com *FOGRA39* a Europa o *SWOP* a l'Amèrica del Nord), gestiona el **negre pur (`K = 100 %`)** amb sobreimpressió controlada al text corrent per evitar halos, i genera PDF compatibles amb els estàndards **PDF/X-1a** i **PDF/X-4** a punt per al lliurament directe a taller.

Més enllà de la quadricromia, la paleta admet **tintes planes** (*spot inks*, com els catàlegs Pantone) i **acabats especials**:

- **Tintes metàl·liques i estampació (*foil*):** en aquesta mateixa guia, el color or (`#d8a21b`) està declarat com a `PANTONE 871 C` amb acabat metàl·lic. En pantalla el veus com un groc ocre net; al PDF/X viatja a la seva pròpia planxa `Separation`, i a la vista Folio 3D brilla com or real en girar el llibre sota la llum.
- :index{term="vernís selectiu"}**Vernís selectiu (brillant, setinat o mat), tinta blanca sobre papers foscos i tintes fluorescents:** es declaren a la paleta o a la coberta i s'inspeccionen planxa a planxa a la vista prèvia de separacions del Sandbox, inclosa la impressió econòmica a **dues tintes** (negre més un únic color corporatiu).

## Encunys i plec complet de coberta

Alguns llibres —àlbums infantils, catàlegs d'arquitectura, edicions de disseny— perforen físicament el paper amb un **encuny**:index{term="encunys"}. En Postext les formes d'encuny viuen a `dieCuts.shapes` i el capítol només les anomena amb `:::diecut{die="finestra"}`. Com mostra :ref{id="die-cut"}, el motor fa que el text esquivi automàticament el forat, reflecteix el retall en mirall sobre el revers del full, afegeix la planxa tècnica `CutContour` al PDF d'impremta i mostra a Folio 3D el forat travessant tants fulls com correspongui.

:index{term="coberta i llom automàtic"}Per a l'enquadernació, el sistema de **coberta d'impremta** (`production` + `cover` + `cover.md`) compon el plec pla complet que mostra :ref{id="print-cover-imposition"}: contracoberta, solapes, marques de plegat, sang, vernissos i un **llom calculat automàticament** a partir del nombre exacte de pàgines del llibre i del gruix real del paper triat. Si canvies el paper o afegeixes vint pàgines al manuscrit, l'amplada del llom i la posició del text del llom es recalculen soles, i pots mantenir versions diferents (per exemple, *Rústica* i *Cartoné*) amb el seu propi ISBN, codi de barres i especificacions tècniques dins del mateix projecte.

## El llibre com a objecte físic: la vista Folio 3D

Una maquetació és un conjunt de plans en dues dimensions, però un llibre acabat és un objecte tridimensional amb pes, textura i llum. La vista **Folio 3D**:index{term="Folio 3D"} (`postext-folio`) —construïda sobre WebGL2— pren exactament les mateixes pàgines que acabes de maquetar i les enquaderna sobre una taula virtual en temps real.

:index{term="Folio 3D!lupa"}:index{term="papers físics (Folio)"}A Folio pots passar pàgines d'una en una arrossegant la cantonada, observar la curvatura real dels fulls prop del llom, activar la lupa comptafils per inspeccionar una tipografia o un microtext, reproduir vídeos directament sobre el full i comprovar si una il·lustració creua bé el plec central sense perdre detall. La :ref{id="paper-stocks"} resumeix els **set papers físics** que simula Folio —des d'un paper Bíblia de 40 g/m² fins a un cartró rígid de 1250 g/m²—: cadascun modifica l'opacitat, la brillantor superficial i el gruix real del bloc de fulls.

:index{term="quaderns (:::paper)"}També pots triar entre enquadernació en rústica (*perfect*), cartoné de llom pla o arrodonit, espiral, grapa o llibre de cartró, intercalar quaderns en un altre paper diferent mitjançant `:::paper{…}` (per exemple, unes làmines fotogràfiques en estucat brillant dins d'una novel·la en paper ivori) i ajustar la taula i la il·luminació d'estudi per veure com reaccionen els vernissos i les tintes metàl·liques en moure el llibre.

:::callout{type="try"}
Prem la pestanya **Folio 3D** a la barra superior del Sandbox. Arrossega una cantonada per passar pàgines, inclina el llibre amb el botó dret i fixa't en la brillantor metàl·lica de l'or `PANTONE 871 C` sobre la coberta i els filets d'aquesta guia. Després obre **Disseny › Folio** i canvia el paper a *Ivori de volum* per notar a l'instant com canvia el gruix del llom, l'opacitat del full i el tacte visual de l'exemplar.
:::

## Llista de control abans d'enviar un PDF/X a impremta

Quan acabis el disseny i vagis a lliurar l'art final a taller, repassa aquests cinc punts des d'**Exportar › Preparació per a impremta** o amb `postext pdf --pdfx`:

1. **Perfil de color i intent de conversió:** selecciona el perfil ICC que demana la teva impremta (*FOGRA39* per a paper estucat europeu, *PSO Uncoated* per a paper sense estucar o *GRACoL* a Amèrica) i confirma que el límit total de tinta (*TAC*) no superi el màxim recomanat.
2. **Sang i marques de tall:** activa `page.cutLines` i verifica que les portadelles, cobertes, bandes d'obertura i làmines a sang s'estenguin 3 mm més enllà del tall final.
3. **Negre pur en text corrent:** comprova a la taula de tintes que el text principal se separa exclusivament a la planxa `K` amb sobreimpressió, evitant text negre compost en quatre planxes.
4. **Separacions de tintes planes i vernissos:** obre l'inspector de tintes del Sandbox i activa o desactiva cada planxa (C, M, Y, K i `PANTONE 871 C`) per verificar que només els elements previstos viatgen en la tinta especial.
5. **Plec de coberta i gruix real:** exporta el plec amb `postext cover` després de fixar el paper real a `folio.paper` perquè l'amplada del llom coincideixi al dècim de mil·límetre amb l'enquadernació definitiva.

## Declarar tintes metàl·liques i vernissos a la configuració

En Postext, una tinta plana amb acabat especial es declara directament a la paleta corporativa; així cada element que fa servir aquest testimoni hereta automàticament la planxa al PDF/X i la brillantor física a Folio 3D:

:::callout{type="syntax" title="Tinta plana metàl·lica a la paleta"}
```json
{
  "id": "gilt",
  "value": {
    "hex": "#d8a21b",
    "model": "spot",
    "spot": {
      "name": "PANTONE 871 C",
      "cmyk": { "c": 15, "m": 38,
                "y": 100, "k": 3 },
      "finish": { "kind": "metallic" }
    }
  }
}
```
:::

## Intercalar papers i usar Folio 3D des de codi

Per afegir un quadern fotogràfic o uns fulls de guarda en un altre paper dins del mateix llibre, n'hi ha prou d'envoltar aquell passatge amb `:::paper` indicant tipus i gramatge (per exemple, `coatedGloss` de 170 g/m²): a Folio 3D veuràs canviar la brillantor i el gruix en passar exactament a aquells fulls.

Si a més vols mostrar una vista prèvia 3D interactiva a la teva botiga editorial o catàleg en línia, el paquet independent `postext-folio` munta qualsevol fitxer `.postext` en unes poques línies de JavaScript sobre WebGL2, conservant l'enquadernació, els acabats metàl·lics, els encunys i la física real del paper sense dependències de servidor ni imatges prerenderitzades.

:::callout{type="concept" title="PDF/X-1a o PDF/X-4 per a la teva impremta?"}
Tria **PDF/X-4** sempre que la teva impremta treballi amb fluxos moderns: conserva transparències natives, capes i colors amb perfil ICC incrustat. Recorre a **PDF/X-1a** només quan un taller clàssic exigeixi transparències aplanades i quadricromia CMYK estricta; Postext genera tots dos estàndards sense tocar el teu llibre.
:::

## Prova en pantalla (*soft-proofing*) i enquadernacions 3D

:index{term="prova en pantalla (soft-proofing)"}El Sandbox ofereix una **prova en pantalla** compartida entre Canvas i Folio 3D que simula el blanc del paper, el negre real sobre paper sense estucar i la gamma del perfil ICC triat, permetent aïllar cada planxa (C, M, Y, K i tintes planes) abans d'imprimir.

:index{term="Folio 3D!enquadernacions"}Folio 3D reprodueix cinc sistemes d'enquadernació reals segons `production` i `folio`: **rústica fresada**, **cartoné** (llom pla o arrodonit), **grapa al cavallet**, **espiral** i **llibre de cartró**, revelant a l'instant com reaccionen el vernís brillant i l'or metàl·lic en canviar la llum.

Abans d'aprovar el tiratge definitiu, revisa també l'obertura real prop del llom, comprova amb la lupa integrada que els peus i microtextos són llegibles a escala 1:1 i baixa el PDF de coberta amb les marques de plegat ja calculades per al teu enquadernador.

### Tancament i arxiu de l'art final

Abans de confirmar la comanda al taller, executa **Revisió** amb el perfil de preflight actiu fins a deixar zero alertes i arxiva junt amb el PDF/X definitiu el paquet `.postext` complet amb les seves fonts i recursos: així qualsevol reimpressió o traducció futura reproduirà exactament el mateix exemplar.
