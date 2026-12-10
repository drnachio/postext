# Com pensa el motor {#engine lead="Hi entren text en Markdown i una configuració de disseny; en surt un arbre virtual on cada lletra, figura i filet té coordenades exactes en mil·límetres. Entremig, una canonada veloç que mesura sense tocar el DOM i convergeix en mil·lisegons." summary="De l'entrada a les quatre sortides: anàlisi, mesura sense DOM, WASM i convergència"}

Per dominar qualsevol eina convé entendre com pensa per dins. Tot i que Postext resol decisions tipogràfiques complexes, la seva arquitectura és sorprenentment neta: funciona com una **canonada determinista** sense efectes secundaris, representada a :ref{id="pipeline-architecture"}. Si li lliures el mateix Markdown, la mateixa configuració i les mateixes fonts, produirà exactament les mateixes pàgines avui, demà, al teu portàtil o en un servidor de producció.

Aquesta naturalesa determinista canvia per complet la manera de treballar. No existeix cap fitxer binari opac que es corrompi ni diferències misterioses entre allò que previsualitzes en pantalla i el que exportes a impremta. Tot neix d'una sola font de veritat i passa sempre per les mateixes quatre etapes verificables: anàlisi semàntica, mesura exacta, composició i renderització.

## Separar el què del com: contingut i configuració

La canonada rep tres ingredients independents que mai no es barregen:

1. **Contingut en Markdown enriquit.** Declara l'estructura i el significat: capítols, epígrafs, paràgrafs, llistes, fórmules, cites a figures, notes al peu, entrades d'índex, exercicis o blocs de pàgines compostes. També inclou metadades YAML opcionals al primer capítol (títol, subtítol i autor).
2. **Configuració de disseny (`config`).** Reuneix les regles formals del llibre: mida de pàgina, marges en mirall, famílies tipogràfiques, interlineat, estils de títol i de requadre, paleta de colors, capçaleres, plantilles de pàgines compostes i paràmetres d'impremta o 3D.
3. **Recursos i fonts.** Les imatges vectorials o fotogràfiques, els models de taula, els vídeos i els fitxers de tipografia (`.woff2`, `.ttf` o `.otf`) que garanteixen que el llibre es mesuri amb les mètriques exactes a qualsevol màquina.

Separar aquests tres plans significa que el mateix manuscrit es pot convertir en una novel·la de butxaca a una columna, en un manual acadèmic a columna i mitja o en una revista de dues columnes canviant únicament la configuració, sense alterar una sola paraula del text.

:::callout{type="concept" title="Una regla irrenunciable del disseny"}
El text que llegeix el lector viu sempre als capítols o als recursos (peus de figura i etiquetes SVG); la configuració desa exclusivament forma i regles. Gràcies a això, corregir una errata o traduir el llibre a un altre idioma no obliga mai a tocar el disseny.
:::

## Pas 1: Anàlisi semàntica del manuscrit

:index{term="analitzador (AST)"}En rebre un capítol, l'**analitzador** recorre el Markdown enriquit i construeix una llista estructurada de blocs: títols amb els seus atributs, paràgrafs amb trams en negreta, cursiva o codi, contenidors delimitats (`:::callout`, `:::exercise`, `::::page`), directives (`:::toc`, `:::index`), fórmules matemàtiques i notes al peu.

Alhora valida la coherència inicial: comprova si les cites `:ref{id="…"}` apunten a recursos declarats, extreu les àncores de referències creuades (`{#engine}`) i associa les definicions de notes amb les seves crides. Els problemes detectats no aturen la composició: queden registrats perquè el tauler **Revisió** et mostri la línia exacta del fitxer on corregir-los.

## Pas 2: Mesurar text sense tocar el DOM

:index{term="mesura sense DOM"}Abans de decidir on es talla una línia o quantes en caben en una columna, el motor necessita saber l'amplada real de cada paraula. En un navegador, l'enfocament ingenu consisteix a inserir el text en un element ocult del DOM i llegir-ne la mida. Aquest mètode obliga el navegador a recalcular estils i geometria (*reflux*) constantment, blocant la interfície durant centenars de mil·lisegons.

Postext evita el DOM del tot, com il·lustra :ref{id="measurement-speed"}. En lloc d'això, consulta les mètriques dels glifs directament sobre un context de canvas lleuger —al navegador o mitjançant una biblioteca de canvas a Node i a la CLI— i desa a la memòria cau l'amplada de cada paraula, síl·laba i espai per a cada combinació de font, pes i cos.

Mesurar amb aritmètica pura sobre mètriques a la memòria cau resulta entre **300 i 600 vegades més ràpid** que interrogar el DOM. A més, garanteix que les fonts estiguin carregades abans de començar: si una família de Google Fonts o un fitxer `.woff2` encara s'està baixant, el motor espera o reexecuta la mesura tan bon punt arriba, evitant salts enganyosos d'última hora.

## Pas 3: Tall de línies en WebAssembly

:index{term="WebAssembly (WASM)"}L'operació més intensa del motor és el **tallador de línies òptim** (l'algorisme de Knuth–Plass que veurem a fons al capítol 4). Tot i que existeix una implementació idèntica en TypeScript com a suport instantani, el nucli s'executa mitjançant un mòdul de **WebAssembly compilat des de Rust** d'amb prou feines trenta kilobytes.

El mòdul WebAssembly es compila en segon pla sense blocar la primera pintura i accelera el tall de paràgrafs entre dues i tres vegades, produint exactament els mateixos talls de línia caràcter per caràcter. Cada línia que genera es desa en una memòria cau indexada pel text, la font, la mesura i els ajustos tipogràfics, de manera que editar un paràgraf només recalcula aquell paràgraf i mai el capítol sencer.

:::callout{type="figures" title="El motor en xifres" placement="top"}
:::columns{count=3 breaks="2,4"}
**300–600× més ràpid**
Mesurar amb mètriques de canvas i aritmètica evita els *refluxos* del DOM i permet compondre capítols sencers entre dues pulsacions de tecla.

**7 passades en bucle**
Estructura, mesura, tall de línies, columnes, flotants, equilibrat i ritme vertical convergeixen en un màxim de 5 iteracions.

**30 KB en WebAssembly**
El tallador Knuth–Plass escrit en Rust s'executa a velocitat nativa i retorna resultats idèntics bit a bit en qualsevol plataforma.

**4 sortides des d'1 arbre**
Canvas, HTML, PDF/X i EPUB 3 llegeixen exactament les mateixes coordenades de l'Arbre Virtual del Document (VDT).

**Edició incremental**
Un canvi en un paràgraf només remaqueta el seu capítol i actualitza els folis següents sense reconstruir el llibre complet.

**100 % determinista**
Sense estats ocults ni dependències de l'amplada de finestra: les mateixes entrades sempre produeixen idèntiques pàgines.
:::
:::

## Pas 4: Set passades i un bucle de convergència

:index{term="bucle de convergència"}Un cop mesurades les paraules, la maquetació pròpiament dita transcorre en **set passades encadenades**:

1. **Estructuració del contingut:** agrupa títols, paràgrafs, contenidors i referències en la seqüència lògica del capítol.
2. **Mesura i partició:** talla cada paràgraf en línies òptimes ajustades a la mesura exacta de la columna o del marc.
3. **Assignació de columnes i pàgines:** reparteix els blocs en pàgines i columnes respectant marges, obertures i salts de paritat.
4. **Col·locació de flotants:** situa cada figura, taula, vídeo o requadre flotant al primer buit lliure posterior a la seva cita.
5. **Resolució de restriccions:** impedeix títols aïllats al peu, elimina línies òrfenes i vídues i ancora les notes al peu de la seva columna.
6. **Equilibrat de columnes:** iguala les alçades de columnes enfrontades mitjançant folgances controlades en espais i títols.
7. **Ritme vertical:** assenta el bloc següent de nou sobre la retícula de línia de base compartida.

Aquestes passades interactuen entre si: rescatar un títol orfe pot empènyer una figura a la pàgina següent, i aquesta figura pot alterar l'equilibri de dues columnes. Per això Postext envolta les passades en el **bucle de convergència** mostrat a :ref{id="convergence-loop"}: col·loca, comprova conflictes, aplica l'ajust de menor cost i repeteix fins que res no canviï —o fins a un límit de cinc iteracions, triant sempre la solució amb menor penalització—.

## Què passa en cada pulsació de tecla

:index{term="Web Worker"}Quan escrius al Sandbox, el motor no llença el llibre sencer a les escombraries. Només torna a analitzar i mesurar el paràgraf que estàs editant, remaqueta el capítol actual dins d'un *Web Worker* per mantenir la interfície fluida a 60 fotogrames per segon i actualitza els folis, capçaleres i índexs dels capítols posteriors únicament quan canvia el nombre total de pàgines del capítol editat.

:index{term="edició incremental"}Si prems una altra tecla abans que acabi el càlcul anterior, el worker cancel·la la passada obsoleta de manera cooperativa i atén immediatament l'estat més recent. A més, en capítols llargs el worker conserva cintes de mesura per paràgraf (`tapesKey`) i reutilitza intactes les referències d'objecte de les pàgines que no han canviat. Així, fins i tot un manual il·lustrat de desenes de pàgines respon amb l'agilitat d'un editor de text pla i sense parpelleigs visuals en repintar la vista prèvia.

## L'Arbre Virtual del Document (VDT)

:index{term="mapa d'origen"}El resultat final de la canonada és l'**Arbre Virtual del Document** (:index{term="VDT (arbre virtual del document)"}VDT): una estructura immutable de pàgines, columnes, blocs, línies, glifs mesurats, figures, taules, ornaments i coordenades reals expressades en mil·límetres i punts. Cada línia conserva a més un mapa d'origen que apunta al caràcter exacte del Markdown d'on prové; gràcies a aquest mapa, un clic sobre qualsevol paraula de la vista prèvia porta el cursor de l'editor exactament a aquell punt.

El VDT no sap res d'HTML, Canvas ni PDF. Aquesta independència és allò que garanteix que tots els renderitzadors —des del previsualitzador del navegador fins al generador de PDF/X per a impremta i el llibre 3D de Folio— pintin exactament el mateix llibre, sense desviacions ni sorpreses en exportar. Com que és un objecte pla i serialitzable, també es pot inspeccionar en proves unitàries, emmagatzemar en memòria cau o comparar pàgina a pàgina entre revisions de Git per detectar regressions visuals.

:::callout{type="syntax" title="Invocar el motor des de codi"}
En qualsevol aplicació JavaScript o TypeScript n'hi ha prou amb quatre línies per compondre un llibre i generar un PDF idèntic al del Sandbox:

```js {title="compondre.js"}
import { buildDocument } from 'postext';
import { renderPdf } from 'postext-pdf';

const vdt = await buildDocument(
  markdown,
  config,
);
const pdf = await renderPdf(vdt, config);
```
:::

## Inspeccionar i depurar la composició

:index{term="depuració (check --json)"}Un dels grans beneficis de tenir un arbre virtual explícit és que pots **inspeccionar cada decisió que va prendre el motor**. En executar `postext check --json` o obrir el tauler **Revisió** del Sandbox, Postext t'assenyala amb precisió de pàgina i línia si una figura s'ha desplaçat, si un codi ha desbordat la caixa, si falta un glif o si dos marcs se solapen.

A més, el VDT conserva mètriques de convergència (`converged: true`), costos tipogràfics i rangs d'origen al Markdown, cosa que permet incloure proves automàtiques de maquetació al teu repositori abans de publicar i blocar qualsevol compilació amb desbordaments o enllaços trencats.

:::callout{type="try"}
Obre el tauler **Revisió** al Sandbox i prova de trencar una referència `:ref{id="…"}` en aquest capítol: el motor localitzarà l'error a l'instant i et retornarà a la línia exacta en un clic.
:::

Aquesta transparència distingeix Postext d'una caixa negra: cada avís porta el número de pàgina, la categoria i el desplaçament exacte al Markdown, cosa que permet automatitzar auditories de maquetació en integració contínua igual que s'executen les proves unitàries del codi. Si un canvi de text o una traducció empeny una taula fora de lloc, deixa una línia fluixa o descompensa un marge, el motor ho detecta abans que arribi al lector o a la impremta.

Amb la canonada clara —Markdown, configuració, mesura sense DOM, tall òptim i arbre virtual—, al capítol següent aprendràs el vocabulari complet per redactar els teus propis capítols nets, expressius i reutilitzables en qualsevol format.
