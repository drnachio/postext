# Glossari essencial {style="glossary" summary="Termes clau de tipografia editorial i del motor Postext"}

**Afinitat (*affinity*).** Valor (`upstream` o `downstream`) que resol en quin extrem visual cau un cursor quan un índex UTF-16 coincideix amb un salt automàtic o un canvi de direcció bidireccional.

**Àncora de text.** Objecte JSON (`TextAnchor`) amb el rang UTF-16, el text i fins a 32 caràcters de context per banda per retrobar marques després de revisions.

**Arbre Virtual del Document (VDT).** Representació intermèdia i immutable d'un llibre maquetat, amb coordenades exactes per a cada línia, glif i figura. Totes les sortides llegeixen el mateix VDT.

**Banda d'obertura.** Franja superior declarativa que obre cada capítol amb número, epígraf, títol i entradeta a sang en el color de la part.

**Bucle de convergència.** Cicle (màxim cinc voltes) on Postext col·loca blocs, detecta conflictes i aplica l'ajust de menor cost fins a estabilitzar la geometria.

**Burasagari (puntuació penjant).** Regla tipogràfica japonesa que permet penjar una coma o un punt lleugerament fora del marge final de la línia per mantenir la densitat uniforme.

**Capçalera viva (*running head*).** Línia superior que mostra el títol del llibre en pàgines parells i el capítol en senars mitjançant marcadors com `{chapterTitle}`.

**Capitular (*drop cap*).** Lletra inicial d'un capítol composta a gran mida que ocupa diverses línies del primer paràgraf (`headings.levels[].dropCap`), sovint seguida d'unes paraules en versaletes.

**Colofó.** Nota editorial al principi o al final d'un llibre que recull les tipografies emprades, les dades de producció i la llicència de l'edició.

**Color de part (`band`).** Testimoni dinàmic redefinit a cada `:::part` amb `palette` que tenyeix portadelles, bandes, epígrafs, folis i cites d'aquella secció.

**Configuració per capes.** Mecanisme que separa els ajustos comuns del llibre (`config`) de les petites diferències pròpies de cada idioma o escriptura (`localized.<idioma>.config`) dins d'un mateix fitxer `.postext`.

**Connector dinàmic (`connector`).** Línia recta, colze ortogonal o arbre vectorial que uneix dos marcs en una pàgina composta i es manté enganxat encara que el text canviï d'alçada.

**CSL (*Citation Style Language*).** Estàndard obert que fa servir `postext-citeproc` per formatar cites bibliogràfiques (`[@clau]`) i llistes de referències segons normes com APA, Chicago o IEEE.

**Encuny (`diecut`).** Tall físic o finestra perforada sobre un o diversos fulls, definit a `dieCuts.shapes` perquè el text envolti el forat i el PDF inclogui la planxa tècnica `CutContour`.

**EPUB 3 (fix i fluid).** Estàndard obert de llibre electrònic. En mode *fix* reprodueix fidelment el plec imprès; en mode *fluid* permet que el lector ajusti cos, font i marges en qualsevol dispositiu.

**Espai entre columnes (*gutter*).** Espai en blanc que separa dues columnes veïnes dins d'una pàgina, o el marge central al costat del plec del llom en un plec obert.

**Flotant.** Figura, taula, vídeo o requadre citat amb `:ref{id="…"}` que el motor col·loca automàticament al primer buit disponible posterior a la seva menció, mai abans de la frase que l'anomena ni fora del seu capítol.

**Flux continu.** Composició on paràgrafs, llistes, notes i flotants avancen automàticament d'una columna i pàgina a la següent, davant les pàgines compostes per plantilles.

**Foli i Folio 3D.** *Foli* és el número imprès d'una pàgina. **Folio 3D** és a més el visor tridimensional sobre WebGL2 que simula paper, gramatge, enquadernació, encunys, tintes metàl·liques i il·luminació d'estudi.

**Furigana (ruby).** Anotació fonètica petita situada sobre o al costat d'un ideograma japonès per indicar-ne la lectura, escrita en Postext amb la sintaxi `{kanji|lectura}`.

**Gris tipogràfic.** Sensació visual de densitat uniforme que ofereix un bloc de text ben compost quan l'espaiat entre paraules i l'interlineat guarden un ritme constant sense esquerdes blanques.

**Gruix de paper.** Gruix físic real d'un full mesurat en micròmetres (µm). Combinat amb el nombre de pàgines determina l'amplada exacta del llom del llibre a la coberta d'impremta i a la vista interactiva Folio 3D.

**IDML.** Format obert basat en XML d'Adobe InDesign que Postext pot exportar (per a acabat en estudi) i inspeccionar en migrar llibres existents.

**Kashida.** Estirament cal·ligràfic dels traços d'enllaç entre lletres àrabs que permet justificar línies sense dividir paraules ni afegir espais artificials.

**Kinsoku.** Conjunt de regles tipogràfiques de xinès i japonès que prohibeixen obrir una línia amb signes de tancament o acabar-la amb signes d'obertura.

**Knuth–Plass.** Algorisme de programació dinàmica (en WebAssembly) que avalua cada paràgraf amb caixes, gomes i penalitzacions per triar talls de línia uniformes.

**Làmina (`plate`).** Il·lustració en pàgina pròpia (o a sang completa sense capçaleres ni folis) després de la seva citació.

**Llom automàtic.** Amplada del llom calculada a partir de les pàgines reals, el gruix del paper (`folio.paper`) i l'enquadernació (`production`).

**Maquetació d'edició (`editing: true`).** Mode de composició de `PostextContent` que conserva espais finals penjants (`hangingSpaces`), espais inicials i paràgrafs o parts buides d'exercicis com a parades reals per al cursor en escriure sobre la pàgina.

**Maquetació per endavant.** Via ràpida de l'editor (`createPageEditor`) que recalcula el paràgraf actiu en ~8 ms mentre el Web Worker recompon el capítol.

**Marcadors dinàmics.** Variables entre claus, com `{chapterTitle}`, `{pageNumber}` o `{attr.lead}`, que omplen cobertes, obertures i capçaleres des del manuscrit.

**Marges en mirall (`mirror: true`).** Regla que interpreta els marges com a *interior* (llom) i *exterior* (tall), intercanviant-los entre pàgina parell i senar.

**Mesura.** Amplada útil d'una columna de text. Per a una lectura extensa i descansada convé mantenir-la entre 45 i 75 caràcters per línia.

**OffsetMap.** Mapa serialitzable en JSON retornat per `applyEdits()` que permet traslladar qualsevol posició UTF-16 (cursors, seleccions o punts de lectura) des d'una revisió anterior a la nova mitjançant `mapOffset()`.

**Òrfena, vídua i línia curta (*runt*).** Els tres defectes clàssics: primera línia aïllada al peu, última aïllada al capdamunt i paraula breu penjant al final de paràgraf.

**Overscan.** Pàgines adjacents per sobre i per sota de la vista que `postext-viewer` manté pintades (dues per defecte) per oferir desplaçament fluid amb memòria acotada.

**Pàgina composta.** Pàgina regida per una plantilla (`pageTemplates`) amb marcs `:::frame{slot="…"}`, retícules repetibles i connectors, on la forma viu a la configuració i el text al Markdown.

**Paquet `.postext`.** Fitxer ZIP obert i autocontingut que reuneix `preset.json`, capítols Markdown per idioma, recursos gràfics, fonts tipogràfiques i textos de coberta (`cover.md`).

**Paritat (vers i recte).** Posició d'una pàgina dins d'un llibre obert: les pàgines parells (**vers**) cauen sempre a l'esquerra i les senars (**recte**) a la dreta.

**Partició de mots (*hyphenation*).** Divisió automàtica de paraules al final de línia segons les regles de l'idioma per evitar buits en text justificat.

**PDF/UA i PDF/X.** Dos estàndards que genera Postext: **PDF/UA** aporta accessibilitat per a lectors de pantalla; **PDF/X** prepara el fitxer per a impremta amb ICC, CMYK, sang i tintes planes.

**PostextViewer (`postext-viewer`).** Paquet oficial del visor incrustable de pàgines que virtualitza el pintat en canvas per finestra lliscant, tradueix seleccions i clics a rangs Markdown i admet marques, capes i edició en viu.

**Preflight.** Auditoria automàtica prèvia a impremta que verifica resolució d'imatges (300 ppp), espai de color, negre pur en text, sangs i traços fins abans d'exportar.

**Ranura de disseny.** Composició vectorial declarativa (caixes, filets, imatges i textos amb marcadors) usada en cobertes, obertures, portadelles i capçaleres vives.

**Retícula de línia de base.** Ritme vertical comú basat en l'interlineat del cos sobre el qual s'assenten totes les línies de text per quedar alineades entre columnes i a través del paper.

**Revisió (tauler).** Auditoria en viu del Sandbox —equivalent a `postext check`— que assenyala desbordaments, contrast insuficient, imatges de baixa resolució o marcs solapats amb salt al Markdown.

**Sang (*bleed*).** Marge exterior de 3 mm que sobresurt de la línia de tall final perquè fons, bandes i fotografies arribin fins a la vora guillotinada sense fils blancs.

**SCORM.** Estàndard de cursos interactius compatible amb Moodle, generat des del Sandbox a partir de llibres amb exercicis `:::exercise`.

**Sobreimpressió (*overprint*).** Regla de preimpressió per la qual una tinta (com el negre del text o un vernís) s'imprimeix damunt del fons en lloc de calar-lo, evitant halos blancs per registre.

**Tall (*trim*).** Mida física final del llibre després de passar per la guillotina de la impremta (per exemple, 210 × 280 mm en aquesta guia).

**TapesKey.** Identificador de capítol al worker (`createLayoutWorker`) que grava les mesures per paràgraf i reutilitza les pàgines intactes sense parpelleigs a `setDocument()`.

**TextRect.** Fragment de geometria retornat per `rangeRects()` per cada tram continu de línia, amb la caixa `rect`, el polígon exacte `quad` (per a rotació o vertical), la `baseline` i el cos `fontSize`.

**Tinta plana (*spot ink*).** Tinta independent de CMYK (com `PANTONE 871 C` en aquesta guia) que viatja a la seva pròpia planxa `Separation` al PDF/X.

**Vernís selectiu (*varnish*).** Acabat d'impremta (brillant, setinat o mat) aplicat sobre una zona concreta que viatja a la seva pròpia planxa i reacciona a la llum a Folio 3D.

**Verovio.** Biblioteca de gravat musical vectorial integrada sota demanda en Postext per compondre partitures escrites en ABC, MusicXML, MEI o Humdrum.

**WebMCP.** Interfície d'eines del Sandbox que permet a un agent d'intel·ligència artificial inspeccionar, corregir i editar llibres en viu dins del navegador.

**Zona segura (`safeArea`).** Rectangle sobre una fotografia o vinyeta que protegeix el motiu principal perquè el motor retalli vores sense malmetre allò essencial.
