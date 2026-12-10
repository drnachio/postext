# Arquitectura del libro y ediciones multilingües {#languages lead="Un libro es mucho más que una suma de capítulos: necesita portada, índice automático, partes con personalidad cromática, cabeceras vivas y la capacidad de viajar a otros idiomas y alfabetos sin duplicar el trabajo de diseño." summary="Anatomía del libro, estilos de capítulo, ranuras de diseño, partes y capas por idioma"}

Hasta aquí hemos cuidado el grano fino de la composición: líneas, párrafos, columnas, figuras y notas. Pero un lector no abre archivos sueltos: sostiene un **libro** con ritmo, jerarquía y memoria propia. En Postext, cada capítulo vive en su propio archivo Markdown dentro de la carpeta del proyecto, y el motor los ensambla en una secuencia continua donde los folios, las cabeceras, los contadores de figuras y el índice analítico fluyen de principio a fin.

La parte superior de :ref{id="book-anatomy-editions"} muestra las seis piezas arquitectónicas que articulan una obra completa: cubierta, índice general, portadillas de parte, aperturas de capítulo, pliegos de texto corrido e índice analítico. Todas nacen de reglas reutilizables en la configuración, nunca de páginas dibujadas manualmente una por una en un programa de escritorio.

## Estilos de título, estilos de capítulo y ranuras de diseño

:index{term="estilos de título"}No todas las secciones de un libro deben vestirse igual. Una cubierta no lleva cabecera ni número de capítulo; un índice suele componerse a una columna con colofón al pie; un apéndice técnico puede requerir un cuerpo ligeramente menor o tres columnas; y el índice analítico vuelve a dos columnas sin numerar. Cada sección pide su propia voz visual sin romper la unidad de la obra.

Postext resuelve esta variedad mediante dos mecanismos limpios:

1. **Estilos de título (`headingStyles`).** Al añadir el atributo `{style="contents"}` o `{style="index"}` a un título `#`, aplicas un conjunto completo de reglas para esa sección: si se numera o no, si entra en el índice, si abre en página par o impar, si lleva capitular (`dropCap: false`) y qué diseño de apertura o cabecera utiliza.
2. :index{term="estilos de capítulo"}**Estilos de capítulo (`chapterStyles`).** Permiten cambiar el formato general de un capítulo entero —por ejemplo, pasar a una columna en un prólogo o cambiar de papel en un cuadernillo de láminas— heredando todo lo demás del diseño principal del libro.

Las cubiertas, las portadillas, las aperturas y las cabeceras vivas se construyen con **ranuras de diseño**: composiciones vectoriales declarativas de cajas, filetes, imágenes y textos con marcadores dinámicos (`{title}`, `{chapterTitle}`, `{chapterNumber}`, `{partTitle}`, `{pageNumber}` o `{attr.lead}`). Cada pieza se ancla a la página, al sangrado o a otra caja vecina —como la banda superior de este capítulo, que crece sola si un título ocupa dos líneas—. Ningún texto del libro se escribe a fuego en la configuración: los marcadores leen siempre del Markdown.

:index{term="diseños reutilizables"}:::callout{type="concept" title="Un diseño reutilizable para toda una colección" placement="top"}
Puedes guardar la configuración visual de un libro —paleta, tipografías, estilos de título, recuadros y cabeceras— como un **diseño** independiente y probarlo en un clic sobre cualquier otro manuscrito, o aplicarlo desde la línea de comandos con `--design` para unificar una colección editorial entera.
:::

## Partes, paletas vivas e índice autogenerado

:index{term="partes y paletas"}Las obras extensas se dividen en bloques temáticos mediante el contenedor `:::part` con número, título y paleta propia (por ejemplo, `palette="band=#8f6408"`). Ese breve bloque al principio del primer capítulo de cada parte produce dos efectos poderosos a la vez:

- **Inserta una portadilla en página impar:** al configurar el salto con `always-odd`, la página par anterior queda limpia en blanco para dar respiro visual y la portadilla abre a la derecha con el número romano, el título y el sumario de capítulos de esa parte.
- **Recolorea dinámicamente todo el libro a partir de ese punto:** todos los elementos enlazados al token de paleta `band` —bandas de apertura, capitulares, epígrafes, números de folio, viñetas y etiquetas de figuras— adoptan automáticamente el color de la parte (azul en la Parte I, oro en la II, verde azulado en la III, bermellón en la IV e índigo en la V) sin duplicar ni un solo estilo.

:index{term="índice general (:::toc)"}El **índice general** se genera en el lugar donde colocas la directiva `:::toc`. Muestra cada parte con su propio color, cada capítulo con su número, su título en Fraunces, su subtítulo tomado del atributo `{summary="…"}`, puntos guía y el folio exacto. Además, `toc.groups.keepTogether: true` impide que el rótulo de una parte quede aislado al final de la página sin sus capítulos.

## Un solo libro, muchos idiomas y escrituras

:index{term="ediciones multilingües"}Traducir un libro maquetado de forma tradicional suele ser una pesadilla: se clona el archivo de diseño por cada idioma y, en cuanto alguien corrige un margen o cambia una tabla, hay que repetir el cambio doce veces a mano.

:index{term="configuración por capas"}Postext elimina ese problema mediante un **único archivo `.postext` multilingüe** con configuración por capas, tal como resume la parte inferior de :ref{id="book-anatomy-editions"} y detalla :ref{id="edition-layers"}:

- **`config` (capa compartida):** guarda la geometría de página, la paleta, los estilos de recuadro, las plantillas y las reglas comunes a todas las ediciones. Si ajustas un margen o cambias el color de parte, el cambio se aplica a todos los idiomas a la vez.
- **`localized.<idioma>.config` (capa ligera por edición):** contiene únicamente los campos que difieren en esa lengua: el código de idioma (`locale`), el diccionario de guionado, las fuentes específicas si cambia el alfabeto (griego, cirílico, árabe o CJK), la dirección de escritura y las traducciones de pies o rótulos de figuras SVG.
- **`chapters.<idioma>`:** cada edición tiene su propia carpeta de capítulos en Markdown traducidos. Las imágenes sin texto, las anclas de cómic y las zonas seguras se comparten una sola vez.

## Traducir viendo la página real en vivo

Al pasar del inglés al español o al alemán, un texto suele alargarse entre un 15 % y un 30 %. Como cada edición de Postext recompone sus columnas y sus flotantes de forma instantánea, quien traduce ve al momento si un título salta a tres líneas, si una figura se desplaza o si una tarjeta en una página compuesta se desborda.

El Sandbox facilita este trabajo mostrando en el panel **Diseño** un selector para alternar entre *Todos los idiomas* (editar la base común) y un idioma concreto (añadir un ajuste solo para esa edición), y permite crear una nueva edición lingüística desde el menú del libro sin salir del navegador.

:::callout{type="try"}
En el panel **Diseño › Colores**, pulsa sobre el color *Color de parte* o abre el menú **Diseños** y prueba a previsualizar temporalmente el diseño *Novela* o *Revista* sobre este libro. Verás cambiar toda la estética editorial en un segundo sin alterar una sola palabra del texto; al descartar la prueba, la guía recupera su aspecto original.
:::

## Organizar un libro por carpetas y capítulos

En el disco, un proyecto de Postext mantiene una estructura limpia que facilita el trabajo en equipo con Git:

- **Capítulos ordenados por idioma:** cada capítulo vive en su propio archivo Markdown dentro de la carpeta del idioma (`chapters/es/`), listado en orden en `preset.json`. Solo el primer archivo lleva bloque YAML inicial (`title`, `subtitle`, `author`) para alimentar los marcadores de la portada y de la cubierta de imprenta.
- :index{term="unir libros (postext join)"}**Unir libros por partes (`postext join`):** cuando varios autores o traductores trabajan en paralelo sobre capítulos distintos, cada uno puede entregar un paquete parcial con `{startAt=N}` en su título de apertura; `postext join` integra los capítulos en su sitio, renombra recursos en conflicto y preserva intacto el diseño común del libro.
- :index{term="numeración romana (:::numbering)"}**Numeración flexible (`:::numbering`):** puedes abrir preliminares en números romanos (`i, ii, iii`) y reiniciar la secuencia arábiga en `1` al comenzar el primer capítulo, sin alterar el índice real de páginas del PDF.

## Diseñar cabeceras vivas, folios y pies de apertura

:index{term="cabeceras vivas y folios"}Las cabeceras y pies de página no son textos fijos repetidos a mano, sino **ranuras de diseño**:index{term="ranuras de diseño"} filtradas por paridad (`parity: "even"` / `"odd"`) y por función de página (`pages: "body"`, `"opener"` o `"blank"`):

- **En páginas de cuerpo:** la página par (verso) muestra el título del libro a la izquierda y la página impar (recto) alinea el capítulo actual (`{chapterTitle}`) a la derecha sobre un filete fino, mientras el folio aparece centrado al pie en el color de la parte.
- **En aperturas de capítulo:** la cabecera superior se oculta para dejar respirar la banda de apertura y el folio permanece centrado al pie en la misma posición (`pages: "opener"`).
- **En páginas en blanco de cortesía:** tanto la cabecera como el folio se suprimen (`pages: "blank"`), dejando la página izquierda completamente limpia y silenciosa antes de cada portadilla y cada capítulo.

## Fuentes por escritura y respaldos abiertos

:index{term="fuentes de respaldo"}Cada familia tipográfica cubre un conjunto concreto de glifos. Mientras las ediciones latinas de esta guía se componen en Fraunces, Lora, Bricolage Grotesque y Geist, las ediciones griega y rusa cambian automáticamente en su capa `localized` a familias con cobertura completa de esos alfabetos, y las ediciones árabe, china y japonesa seleccionan fuentes diseñadas específicamente para su escritura. Si trabajas con una tipografía comercial con licencia restringida, puedes declararla con `redistributable: false` y asociarle una fuente abierta de respaldo (`fallback`) con ancho equivalente para compartir paquetes sin vulnerar licencias.

## Cómo añadir un nuevo idioma a un libro existente

Cuando tu primera edición está terminada y quieres lanzar una traducción, el flujo de trabajo multilingüe de Postext se resume en cuatro pasos claros:

1. **Crea la nueva edición en el mismo paquete:** en el Sandbox elige *Libros › Añadir un idioma…* (o crea la carpeta `chapters/<idioma>/` en disco). No clones jamás el proyecto ni dupliques `config`.
2. **Traduce los capítulos y los pies:** traduce los archivos Markdown conservando intactos los identificadores (`{#engine}`, `:ref{id="…"}` y `slot="…"`), y añade en `localized.<idioma>.resources` únicamente los pies de figura, tablas y textos alternativos traducidos.
3. **Ajusta solo lo que cambia en esa escritura:** si pasas a otro alfabeto o dirección (como árabe o japonés), añade las familias tipográficas y reglas de puntuación en `localized.<idioma>.config`.
4. **Valida todas las ediciones a la vez:** ejecuta `postext check --locale <idioma>` para cada edición y verifica que ninguna traducción genera avisos de glifos ausentes, desbordes ni saltos no deseados.

:::callout{type="concept" title="Un cambio de diseño llega a doce idiomas al instante"}
Gracias a la configuración por capas, corregir un margen o cambiar el tamaño de los epígrafes en `config` actualiza automáticamente todas las ediciones lingüísticas del libro sin romper las particularidades de ningún alfabeto.
:::

## Cómo se declara una capa de idioma

Observa lo compacta que resulta la herencia por capas para que inglés y árabe convivan con español en el mismo `.postext`:

```json {title="capas.json"}
"localized": {
  "en": { "config": { "locale": "en-us" } },
  "ar": { "config": { "locale": "ar" } }
}
```

## Probar diseños alternativos sin riesgo

Desde **Diseño › Diseños** en el Sandbox puedes previsualizar cualquier estilo guardado (*Novela*, *Manual*, *Revista*) o aplicarlo desde la terminal con `--design`; si no te convence, descartas la prueba sin tocar el texto ni las traducciones.

Este mismo principio de separación entre contenido y forma nos permitirá dar un salto más allá en la Parte III: abandonar el texto corrido tradicional para construir páginas compuestas por plantillas, cómics rotulados, partituras musicales y cuadernos de ejercicios interactivos.
