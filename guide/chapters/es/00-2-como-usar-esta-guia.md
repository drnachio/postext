# Cómo usar esta guía {style="front-double" toc="false"}

Este manual explica qué es Postext, cómo funciona por dentro y cómo dominar sus herramientas, desde escribir tu primer capítulo en Markdown hasta enviar un libro a imprenta o publicarlo en pantalla.

:::callout{type="concept" title="Cinco recorridos rápidos"}
- **Autores y documentación:** capítulos 1 y 3 (Markdown), 6 (figuras, tablas y notas) y 10 (Sandbox y salidas).
- **Diseñadores editoriales:** Parte II completa (capítulos 4 a 7) sobre rejilla, columnas, paletas y ediciones multilingües.
- **Libros de texto, cómics y música:** capítulos 8 y 9 con plantillas, rotulación, partituras y ejercicios vivos.
- **Preimpresión y automatización:** capítulos 11 y 12 sobre CMYK, tintas metálicas, Folio 3D, CLI, InDesign y agentes IA.
- **Desarrolladores y plataformas:** Parte V (capítulos 13 a 15) sobre `postext-viewer`, geometría, anclas, edición, Node y CSP.
:::

## Un libro compuesto por sí mismo

Cada página que tienes delante la compone el motor a partir de texto plano y una única configuración: portadillas en cinco colores, capitulares, cabeceras, diagramas, cómic, partitura, ejercicios e índices se recalculan al instante sin tocar nada a mano.

En el Sandbox de [el sitio oficial de Postext](https://postext.dev) puedes editar cualquier frase, cambiar la paleta o el tamaño de página y ver cómo se reequilibran todas las columnas al instante, descargar tu `.postext` para Folio 3D o restaurar el original en un clic.

:::columnbreak

## Sobre esta edición

**Producción y tipografía.** Compuesto en *Fraunces* (títulos y capitulares), *Lora* (cuerpo), *Bricolage Grotesque* (epígrafes), *Geist* (interfaz, tablas y pies) y *Geist Mono* (código), todas bajo licencia abierta SIL OFL. Los diagramas son SVG vectoriales dibujados a escala unificada (4 u/mm) con texto nítido y seleccionable en el PDF final.

**Tinta especial y cubierta.** El color oro está declarado como tinta plana metálica `PANTONE 871 C`, y la cubierta física incluye reserva de barniz brillo y lomo calculado automáticamente según el calibre del papel en Folio 3D.

:::callout{type="try" title="Cómo seguir los ejemplos"}
Encontrarás recuadros *Pruébalo en el Sandbox* con experimentos breves sobre esta misma guía y bloques *En el Markdown* con la sintaxis exacta que produce cada resultado.
:::

## Código abierto y comunidad

Postext y esta guía se distribuyen bajo **licencia abierta MIT** para proyectos personales, editoriales comerciales o plataformas educativas. El código fuente, los ejecutables de la CLI, el skill `postext-port`, la documentación y los foros viven en [el repositorio oficial en GitHub](https://github.com/drnachio/postext), donde puedes consultar casos tipográficos o compartir tu archivo `.postext`.
