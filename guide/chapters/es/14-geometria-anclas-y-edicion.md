# Geometría, anclas, marcas y edición en página {#geometria-edicion lead="Traducir un rango del Markdown a píxeles exactos en la página —y recorrer el camino inverso desde un clic o una pulsación— hace posible subrayar, comentar, conservar notas tras revisiones y escribir directamente sobre un libro maquetado." summary="API de geometría, anclas resistentes a revisiones, siete marcas editoriales y edición directa"}

:index{term="integración!geometría y anclas"}Una de las ideas más potentes de Postext es que el motor no olvida de dónde vino cada letra. Cada línea del `VDTDocument` conserva su vínculo exacto con los índices UTF-16 del Markdown original. Gracias a esa memoria, cuatro módulos independientes y componibles —geometría, anclas, marcas y edición— convierten páginas estáticas en superficies plenamente interactivas, tanto dentro de `postext-viewer` como sobre tu propio renderizador.

## Traducir entre el Markdown y la página

Las seis funciones principales de geometría se exportan desde `postext` y `postext/geometry`. Son operaciones de solo lectura que nunca remaquetan el documento y aplican exactamente el mismo cálculo de posición que los renderizadores de canvas, HTML y PDF. Por eso funcionan sin código especial en texto justificado, guiones de partición, escritura bidireccional, páginas verticales, capitulares, marcos compuestos girados y bocadillos de cómic, tal como ilustra :ref{id="dev-geometry-anchors"}.

### De un rango a sus cajas: `rangeRects` y `caretRect`

La función `rangeRects()` devuelve un fragmento `TextRect` por cada tramo continuo de línea que cubre el rango, ordenado por página y en orden lógico de lectura. Si la selección cruza un salto de página o mezcla árabe y español en la misma línea, recibirás únicamente los tramos visuales reales. Cada fragmento aporta:

- **`rect`:** la caja delimitadora alineada a los ejes del pliego, suficiente para páginas horizontales sin rotación.
- **`quad`:** las cuatro esquinas exactas del polígono siguiendo el avance de la línea. Dibujar este polígono garantiza fidelidad en escritura vertical, marcos girados y bocadillos inclinados.
- **`baseline` y `fontSize`:** el segmento exacto de la línea de base (ideal para subrayados) y el cuerpo en píxeles de ese tramo.

Para dibujar un cursor entre dos caracteres, `caretRect()` devuelve un segmento `CaretLine` (`from` y `to`) ya orientado según el marco o la escritura. En un salto automático de línea —o en una frontera bidireccional—, un mismo índice corresponde a dos puntos visuales: el final de una línea y el principio de la siguiente. La propiedad `affinity` (`'upstream'` o `'downstream'`) resuelve esa ambigüedad indicando a qué lado se pega el cursor. Guardar ese campo junto al desplazamiento evita que el cursor salte de línea al volver a pintar.

### De un punto en la página al texto: `caretAt`, `wordAt` y `blockAt`

En sentido contrario, tres consultas responden a distintas granularidades a partir de unas coordenadas `(x, y)` medidas en píxeles del pliego:

- **`caretAt()`** localiza la frontera entre caracteres más próxima al clic, junto con su `affinity` y su `blockId`. En los márgenes devuelve `null`; si prefieres obtener siempre la parada de texto más cercana aunque el usuario pulse fuera de la columna, utiliza `caretNear()`.
- **`wordAt()`** expande ese punto hasta abarcar la palabra completa mediante `Intl.Segmenter` en el idioma del documento (incluidos chino y japonés), manteniendo el resultado dentro del bloque y excluyendo delimitadores Markdown pegados como `**` o `_`.
- **`blockAt()`** devuelve el rango íntegro del párrafo o bloque alcanzado, incluso si se parte entre dos columnas o dos páginas, lo que resulta perfecto para comentar bloques enteros.

Estas consultas contemplan también detalles del oficio tipográfico: un clic en la mitad izquierda o derecha de una capitular sitúa el cursor antes o después, la puntuación colgante CJK se resuelve detrás del signo y en marcos superpuestos prevalece el superior.

:::callout{type="syntax" title="Resaltar la palabra pulsada en un canvas"}
```js
import { wordAt, rangeRects }
  from 'postext';

const r = canvas.getBoundingClientRect();
const sx = doc.pages[0].width / r.width;
const sy = doc.pages[0].height / r.height;
const x = (e.clientX - r.left) * sx;
const y = (e.clientY - r.top) * sy;

const w = wordAt(doc, 0, x, y, markdown);
if (w) {
  const boxes = rangeRects(doc, w);
  paintBoxes(ctx, boxes);
}
```
:::

### Paradas precisas y libros de varios capítulos

Todas las consultas comparten un criterio unificado sobre dónde puede detenerse un cursor: respeta el *kerning* real letra por letra, cubre la altura completa junto a una capitular, entra en los chips `:chip[…]`, recorre enunciados y opciones de ejercicios, y gira dentro de títulos de banda o bocadillos de cómic. En cambio, las celdas de tabla, las glosas *ruby* y los números automáticos de ejercicios no admiten cursor.

Cuando una página compuesta arrastra contenido desde otro capítulo, pasa `ownChapter` y `chapter` en las opciones para distinguir a qué archivo Markdown pertenece cada rango. Además, `postext/geometry` expone primitivas de bajo nivel como `moveCaret()` y `blockFrameMatrix()` si prefieres construir tu propio cursor con flechas adaptadas a escritura vertical o de derecha a izquierda.

## Anclas que sobreviven a las revisiones

Un rango numérico `{ start, end }` solo sirve mientras nadie modifique una coma por encima de ese punto. En cuanto el autor añade dos líneas al inicio del capítulo, todos los comentarios posteriores quedan desplazados y apuntan a palabras equivocadas.

El módulo `postext/annotate` resuelve este problema con funciones puras que operan directamente sobre cadenas —sin DOM, sin canvas y con resultados idénticos en navegador, worker y servidor—. En lugar de almacenar coordenadas desnudas, guarda un **ancla de texto** generada con `textAnchor()`. Ese objeto JSON ligero conserva el rango original, las palabras exactas y hasta 32 caracteres de contexto antes y después (`before` y `after`), recortados siempre sin partir pares suplentes UTF-16. También admite rangos vacíos (`start === end`) para anclar puntos de inserción o marcapáginas.

Al reabrir el capítulo tras una revisión externa, invoca `resolveAnchor()`. La búsqueda procede de forma determinista desde lo más estricto hasta lo más flexible: primero comprueba la posición original; si falló, busca el texto con todo su contexto; después reduce progresivamente el contexto a la mitad (16, 8 y 4 caracteres por lado) y, como último intento en rangos con texto, busca el fragmento solo. Nunca adivina ante un empate: si hay más de una coincidencia en el nivel activo, se detiene y entrega hasta 64 candidatos. La :ref{id="dev-anchor-states"} resume los cuatro estados posibles y cómo conviene tratar cada uno dentro de tu flujo de revisión.

### Aplicar cambios controlados: `applyEdits` y `mapOffset`

Cuando es tu propia aplicación quien modifica el texto —por ejemplo, al aceptar sugerencias de corrección—, no hace falta rebuscar las demás anclas a ciegas. La función `applyEdits()` aplica una lista de ediciones no solapadas en una sola pasada y devuelve el nuevo Markdown, todas las anclas ya desplazadas (con una bandera `touched` si alguna edición alteró su propio texto) y un mapa `OffsetMap` serializable en JSON.

Con ese mapa, la función `mapOffset()` traslada cualquier otra posición externa —el cursor de un colaborador, una selección activa o el punto de lectura— a la revisión nueva eligiendo si un punto de inserción se queda `'before'` o `'after'` del texto añadido.

En tu base de datos, el patrón más limpio consiste en guardar una tabla de revisiones de capítulo (`markdown` intacto y `edit_map` opcional) y asociar cada comentario a un par capítulo-revisión junto con el JSON del ancla y su estado (`placed`, `touched`, `ambiguous` o `detached`), manteniendo trazabilidad completa de cada revisión y de sus autores.

## Siete marcas editoriales listas para pintar

Una vez resueltas tus anclas sobre el Markdown vigente, llega el momento de dibujarlas sobre las páginas. La función `layoutAnnotations()` convierte una lista de anotaciones en formas vectoriales listas para pintar en canvas con `paintAnnotations()` o superponer como SVG mediante `annotationsSvg()`, además de identificar qué marca está bajo un clic usando `annotationAt()`.

La :ref{id="dev-annotation-marks"} muestra el aspecto real de los siete tipos disponibles y la :ref{id="dev-mark-kinds"} detalla sus campos. Todas las proporciones se escalan al cuerpo tipográfico del texto marcado para armonizar con cualquier tamaño de letra: el tachado cruza el centro óptico de las minúsculas, el subrayado respeta la línea de base (o el costado derecho en escritura vertical) y los colores por defecto garantizan un contraste mínimo de 3:1 tanto sobre papel blanco como sobre fondo oscuro.

Además, `layoutAnnotations()` resuelve colisiones automáticamente en cada página: empuja hacia delante las pastillas de sustituciones o inserciones que coinciden en la misma línea y apila con orden los banderines de notas en el margen (`noteSide: 'nearest'`, `'start'` o `'end'`) para que nunca se pisen ni se salgan del pliego.

En páginas RTL y verticales, las marcas siguen el mismo flujo sin ajustes extra: las banderas pasan al margen de inicio o fin y las pastillas giran con el marco. Además, puedes ajustar `fontFamily`, `highlightOpacity` (0,35 por defecto), `paper` (para papel oscuro) y `pages` para acotar hojas concretas. Recalcula `layoutAnnotations()` solo al cambiar el documento o las marcas, nunca en cada fotograma.

Al pintar en tu canvas, dibuja la página primero y las marcas encima; como SVG sobre imágenes, cada marca lleva `<g data-annotation="id" data-kind="…">` y `annotationAt()` identifica las marcas bajo cualquier clic.

:::callout{type="syntax" title="Calcular y pintar marcas en canvas o SVG" placement="top"}
```js
import {
  layoutAnnotations,
  paintAnnotations,
  annotationsSvg,
} from 'postext/annotate';

const shapes = layoutAnnotations(doc, [
  { id: 'r1', kind: 'highlight', range },
  { id: 'r2', kind: 'replace',
    range: r2, text: 'enviar' },
  { id: 'r3', kind: 'note',
    range: r3, label: '1' },
]);
paintAnnotations(ctx, shapes, {
  pageIndex: 0,
  scale: 2,
});
const svg = annotationsSvg(
  shapes, doc.pages[0], { pageIndex: 0 },
);
```
:::

## Escribir directamente sobre la página

:index{term="integración!edición en página"}Mostrar páginas y anotarlas cubre la lectura y la revisión, pero muchos gestores editoriales quieren ir un paso más allá: que el autor haga clic en una columna maquetada y escriba directamente sobre el libro como en un procesador de textos, viendo cómo fluyen las líneas, las columnas, las notas y los ejercicios al instante sin abandonar jamás la vista final.

Postext ofrece tres niveles de entrada según cómo almacene tu aplicación el documento:

1. **Editor llave en mano:** usa `createPageEditor()` o `<PageEditor>` si guardas Markdown. Una sola llamada coordina visor editable, worker, historial y previsión por adelantado.
2. **Bucle propio sobre Markdown:** activa `editable: true` junto a `applyEdit()` si gestionas tu propio worker o historial.
3. **Modelo propio:** con un árbol de nodos o documento colaborativo, el visor emite eventos `edit` sobre el Markdown para traducirlos a tus operaciones internas.

### La maquetación de edición (`editing: true`)

Componer para imprenta y componer mientras alguien teclea exigen reglas distintas para los espacios invisibles. En imprenta, Postext limpia espacios sobrantes al final de una línea y descarta párrafos vacíos; al escribir, en cambio, pulsar la barra espaciadora o Intro debe hacer avanzar el cursor y abrir un sitio visible donde seguir tecleando.

Activar `editing: true` en `PostextContent` resuelve esta tensión sin alterar el diseño: conserva espacios internos e iniciales, deja colgar espacios finales (`hangingSpaces`) sin desajustar líneas justificadas y da paradas de cursor a párrafos y partes vacías de ejercicios. Al exportar a PDF o EPUB, compila sin `editing: true` para limpiarlos.

### El editor de páginas y la maquetación por adelantado

El módulo `postext-viewer/editor` une todas estas piezas en una experiencia de escritura fluida (:ref{id="dev-editing-loop"}). Tras cada pulsación, `applyEdit()` actualiza el Markdown escapando sintaxis conflictiva (`syntax: 'text'`) y `createHistory()` agrupa las ráfagas en pasos de deshacer.

Para pintar cada letra antes del siguiente fotograma de 60 Hz sin esperar al Web Worker, el editor activa `ahead: true` (`createLayoutAhead`): recalcula localmente el párrafo activo en **8,3 ms de mediana** (194 de 200 teclas), mientras el worker recompone el capítulo completo en segundo plano y `setDocument()` intercambia páginas sin parpadeos.

### Control desde la interfaz y guardado seguro

Conectar la barra de herramientas es inmediato: `apply()` ejecuta cualquier `inputType` (por ejemplo negrita, cursiva o inserción de enlace), `undo()` y `redo()` gobiernan el historial y `onEdit` con `preventDefault()` protege zonas bloqueadas o aprobadas. Para cambios externos usa `setMarkdown()`, `setConfig()` y `settled()`, persiste el texto en el evento `change` y actualiza el DOM auxiliar solo en `layout`. En React, `<PageEditor>` se importa desde `postext-viewer/editor/react` (sin arrastrar el worker si solo usas el visor), y con un modelo propio `editable: true` entrega cada tecla, pegado e IME como evento `edit` listo para sincronizar con tu estado colaborativo o árbol de documentos.

:::callout{type="syntax" title="Montar el editor completo en una llamada" placement="top"}
```js
import { createPageEditor }
  from 'postext-viewer/editor';

const ed = await createPageEditor(el, {
  markdown,
  config,
  fonts: { resolve: fontFileUrl },
});
ed.on('change', ({ markdown }) => {
  store.save(markdown);
});
ed.on('layout', ({ document }) => {
  updatePageCounter(document);
});
```
:::

### Qué conviene recordar antes de activar edición directa

Antes de abrir la escritura sobre la página en tu aplicación, comprueba tres reglas sencillas:

- **Separa edición e imprenta:** activa `editing: true` solo mientras el autor escribe, para conservar espacios colgantes y párrafos vacíos; al exportar PDF, EPUB o pruebas finales, compila sin esa marca.
- **No bloquees el fotograma de escritura:** persiste el Markdown en el evento síncrono `change` (con *debounce* hacia tu servidor), pero actualiza contadores de página o paneles del DOM únicamente en el evento `layout`.
- **Reutiliza el worker entre capítulos:** pasa tu instancia de `createLayoutWorker()` en la opción `worker` para no recargar fuentes al cambiar de capítulo, y recuerda llamar a `destroy()` al desmontar la vista.
- **Mide sobre capítulos reales:** prueba ráfagas de escritura, Intro y Retroceso sobre tus propios capítulos extensos para confirmar que la latencia se mantiene por debajo de un fotograma de 60 Hz.

Con la geometría, las anclas, las marcas y la edición interactiva resueltas en el navegador, el último capítulo lleva el mismo motor al servidor y repasa los requisitos de memoria, rendimiento y seguridad en producción. Si prefieres no mantener tu propio flujo de composición en el cliente, allí verás también cómo automatizar pruebas, exportaciones y validaciones desde Node o desde la línea de comandos.
