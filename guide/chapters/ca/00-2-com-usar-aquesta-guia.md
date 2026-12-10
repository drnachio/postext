# Com usar aquesta guia {style="front-double" toc="false"}

Aquest manual explica què és Postext, com funciona per dins i com dominar-ne les eines, des d'escriure el primer capítol en Markdown fins a enviar un llibre a impremta o publicar-lo en pantalla.

:::callout{type="concept" title="Cinc recorreguts ràpids"}
- **Autors i documentació:** capítols 1 i 3 (Markdown), 6 (figures, taules i notes) i 10 (Sandbox i sortides).
- **Dissenyadors editorials:** Part II sencera (capítols 4 a 7) sobre retícula, columnes, paletes i edicions multilingües.
- **Llibres de text, còmics i música:** capítols 8 i 9 amb plantilles, retolació, partitures i exercicis vius.
- **Preimpressió i automatització:** capítols 11 i 12 sobre CMYK, tintes metàl·liques, Folio 3D, CLI, InDesign i agents IA.
- **Desenvolupadors i plataformes:** Part V (capítols 13 a 15) sobre `postext-viewer`, geometria, àncores, edició, Node i CSP.
:::

## Un llibre compost per ell mateix

Cada pàgina que tens davant la compon el motor a partir de text pla i una única configuració: portadelles en cinc colors, capitulars, capçaleres, diagrames, còmic, partitura, exercicis i índexs es recalculen a l'instant sense tocar res a mà.

Al Sandbox del [lloc oficial de Postext](https://postext.dev) pots editar qualsevol frase, canviar la paleta o la mida de pàgina i veure com es reequilibren les columnes, baixar el `.postext` per a Folio 3D o restaurar l'original.

:::columnbreak

## Sobre aquesta edició

**Producció i tipografia.** Compost en *Fraunces* (títols i capitulars), *Lora* (cos), *Bricolage Grotesque* (epígrafs), *Geist* (interfície, taules i peus) i *Geist Mono* (codi), totes sota llicència oberta SIL OFL. Els diagrames són SVG vectorials dibuixats a escala unificada (4 u/mm) amb text nítid i seleccionable al PDF final.

**Tinta especial i coberta.** El color or està declarat com a tinta plana metàl·lica `PANTONE 871 C`, i la coberta física inclou reserva de vernís brillant i llom calculat automàticament segons el gruix del paper a Folio 3D.

:::callout{type="try" title="Com seguir els exemples"}
Trobaràs requadres *Prova-ho al Sandbox* amb experiments breus sobre aquesta mateixa guia i blocs *Al Markdown* amb la sintaxi exacta que produeix cada resultat.
:::

## Codi obert i comunitat

Postext i aquesta guia es distribueixen sota **llicència oberta MIT** per a projectes personals, editorials comercials o plataformes educatives. El codi font, els executables de la CLI, el skill `postext-port`, la documentació i els fòrums viuen al [repositori oficial a GitHub](https://github.com/drnachio/postext), on pots consultar casos tipogràfics, proposar millores o compartir el teu fitxer `.postext` amb la comunitat.
