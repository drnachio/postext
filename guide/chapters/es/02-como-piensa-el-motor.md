# Cómo piensa el motor {#engine lead="Entran texto en Markdown y una configuración de diseño; sale un árbol virtual donde cada letra, figura y filete tiene coordenadas exactas en milímetros. En medio, una tubería veloz que mide sin tocar el DOM y converge en milisegundos." summary="De la entrada a las cuatro salidas: análisis, medición sin DOM, WASM y convergencia"}

Para dominar cualquier herramienta conviene entender cómo piensa por dentro. Aunque Postext resuelve decisiones tipográficas complejas, su arquitectura es sorprendentemente limpia: funciona como una **tubería determinista** sin efectos secundarios, representada en :ref{id="pipeline-architecture"}. Si le entregas el mismo Markdown, la misma configuración y las mismas fuentes, producirá exactamente las mismas páginas hoy, mañana, en tu portátil o en un servidor de producción.

Esta naturaleza determinista cambia por completo la manera de trabajar. No existe un archivo binario opaco que se corrompa ni diferencias misteriosas entre lo que previsualizas en pantalla y lo que exportas a imprenta. Todo nace de una sola fuente de verdad y pasa siempre por las mismas cuatro etapas verificables: análisis semántico, medición exacta, composición y renderizado.

## Separar el qué del cómo: contenido y configuración

La tubería recibe tres ingredientes independientes que nunca se mezclan:

1. **Contenido en Markdown enriquecido.** Declara la estructura y el significado: capítulos, epígrafes, párrafos, listas, fórmulas, citas a figuras, notas al pie, entradas de índice, ejercicios o bloques de páginas compuestas. También incluye metadatos YAML opcionales en el primer capítulo (título, subtítulo y autor).
2. **Configuración de diseño (`config`).** Reúne las reglas formales del libro: tamaño de página, márgenes en espejo, familias tipográficas, interlineado, estilos de título y de recuadro, paleta de colores, cabeceras, plantillas de páginas compuestas y parámetros de imprenta o 3D.
3. **Recursos y fuentes.** Las imágenes vectoriales o fotográficas, los modelos de tabla, los vídeos y los archivos de tipografía (`.woff2`, `.ttf` u `.otf`) que garantizan que el libro se mida con las métricas exactas en cualquier máquina.

Separar estos tres planos significa que el mismo manuscrito puede convertirse en una novela de bolsillo a una columna, en un manual académico a columna y media o en una revista de dos columnas cambiando únicamente la configuración, sin alterar una sola palabra del texto.

:::callout{type="concept" title="Una regla irrenunciable del diseño"}
El texto que lee el lector vive siempre en los capítulos o en los recursos (pies de figura y etiquetas SVG); la configuración guarda exclusivamente forma y reglas. Gracias a ello, corregir una errata o traducir el libro a otro idioma nunca obliga a tocar el diseño.
:::

## Paso 1: Análisis semántico del manuscrito

:index{term="analizador (AST)"}Al recibir un capítulo, el **analizador** recorre el Markdown enriquecido y construye una lista estructurada de bloques: títulos con sus atributos, párrafos con tramos en negrita, cursiva o código, contenedores delimitados (`:::callout`, `:::exercise`, `::::page`), directivas (`:::toc`, `:::index`), fórmulas matemáticas y notas al pie.

Al mismo tiempo valida la coherencia inicial: comprueba si las citas `:ref{id="…"}` apuntan a recursos declarados, extrae los anclajes de referencias cruzadas (`{#engine}`) y asocia las definiciones de notas con sus llamadas. Los problemas detectados no detienen la composición: quedan registrados para que el panel **Revisión** te muestre la línea exacta del archivo donde corregirlos.

## Paso 2: Medir texto sin tocar el DOM

:index{term="medición sin DOM"}Antes de decidir dónde se corta una línea o cuántas caben en una columna, el motor necesita conocer el ancho real de cada palabra. En un navegador, el enfoque ingenuo consiste en insertar el texto en un elemento oculto del DOM y leer su tamaño. Ese método obliga al navegador a recalcular estilos y geometría (*reflow*) constantemente, bloqueando la interfaz durante cientos de milisegundos.

Postext evita el DOM por completo, como ilustra :ref{id="measurement-speed"}. En su lugar, consulta las métricas de los glifos directamente sobre un contexto de canvas ligero —en el navegador o mediante una biblioteca de canvas en Node y en la CLI— y guarda en caché el ancho de cada palabra, sílaba y espacio para cada combinación de fuente, peso y cuerpo.

Medir con aritmética pura sobre métricas en caché resulta entre **300 y 600 veces más rápido** que interrogar al DOM. Además, garantiza que las fuentes estén cargadas antes de empezar: si una familia de Google Fonts o un archivo `.woff2` aún está descargando, el motor espera o reejecuta la medición en cuanto llega, evitando saltos engañosos de última hora.

## Paso 3: Corte de líneas en WebAssembly

:index{term="WebAssembly (WASM)"}La operación más intensa del motor es el **cortador de líneas óptimo** (el algoritmo de Knuth–Plass que veremos a fondo en el capítulo 4). Aunque existe una implementación idéntica en TypeScript como respaldo instantáneo, el núcleo se ejecuta mediante un módulo de **WebAssembly compilado desde Rust** de apenas treinta kilobytes.

El módulo WebAssembly se compila en segundo plano sin bloquear la primera pintura y acelera el corte de párrafos entre dos y tres veces, produciendo exactamente los mismos cortes de línea carácter por carácter. Cada línea que genera se guarda en una caché indexada por su texto, fuente, medida y ajustes tipográficos, de modo que editar un párrafo solo recalcula ese párrafo y nunca el capítulo entero.

:::callout{type="figures" title="El motor en cifras" placement="top"}
:::columns{count=3 breaks="2,4"}
**300–600× más rápido**
Medir con métricas de canvas y aritmética evita los *reflows* del DOM y permite componer capítulos enteros entre dos pulsaciones de tecla.

**7 pasadas en bucle**
Estructura, medición, corte de líneas, columnas, flotantes, equilibrado y ritmo vertical convergen en un máximo de 5 iteraciones.

**30 KB en WebAssembly**
El cortador Knuth–Plass escrito en Rust se ejecuta a velocidad nativa y devuelve resultados idénticos bit a bit en cualquier plataforma.

**4 salidas desde 1 árbol**
Canvas, HTML, PDF/X y EPUB 3 leen exactamente las mismas coordenadas del Árbol Virtual del Documento (VDT).

**Edición incremental**
Un cambio en un párrafo solo remaqueta su capítulo y actualiza los folios siguientes sin reconstruir el libro completo.

**100 % determinista**
Sin estados ocultos ni dependencias del ancho de ventana: las mismas entradas siempre producen idénticas páginas.
:::
:::

## Paso 4: Siete pasadas y un bucle de convergencia

:index{term="bucle de convergencia"}Una vez medidas las palabras, la maquetación propiamente dicha transcurre en **siete pasadas encadenadas**:

1. **Estructuración del contenido:** agrupa títulos, párrafos, contenedores y referencias en la secuencia lógica del capítulo.
2. **Medición y partición:** corta cada párrafo en líneas óptimas ajustadas a la medida exacta de la columna o del marco.
3. **Asignación de columnas y páginas:** reparte los bloques en páginas y columnas respetando márgenes, aperturas y saltos de paridad.
4. **Colocación de flotantes:** sitúa cada figura, tabla, vídeo o recuadro flotante en el primer hueco libre posterior a su cita.
5. **Resolución de restricciones:** impide títulos aislados al pie, elimina líneas huérfanas y viudas y ancla las notas al pie de su columna.
6. **Equilibrado de columnas:** iguala las alturas de columnas enfrentadas mediante holguras controladas en espacios y títulos.
7. **Ritmo vertical:** asienta el bloque siguiente de nuevo sobre la rejilla de línea base compartida.

Estas pasadas interactúan entre sí: rescatar un título huérfano puede empujar una figura a la página siguiente, y esa figura puede alterar el equilibrio de dos columnas. Por eso Postext envuelve las pasadas en el **bucle de convergencia** mostrado en :ref{id="convergence-loop"}: coloca, comprueba conflictos, aplica el ajuste de menor coste y repite hasta que nada cambie —o hasta un tope de cinco iteraciones, eligiendo siempre la solución con menor penalización—.

## Qué ocurre en cada pulsación de tecla

:index{term="Web Worker"}Cuando escribes en el Sandbox, el motor no tira el libro entero a la basura. Solo vuelve a analizar y medir el párrafo que estás editando, remaqueta el capítulo actual dentro de un *Web Worker* para mantener la interfaz fluida a 60 fotogramas por segundo y actualiza los folios, cabeceras e índices de los capítulos posteriores únicamente cuando cambia el número total de páginas del capítulo editado.

:index{term="edición incremental"}Si pulsas otra tecla antes de que termine el cálculo anterior, el trabajador cancela la pasada obsoleta de forma cooperativa y atiende inmediatamente el estado más reciente. Además, en capítulos largos el worker conserva cintas de medida por párrafo (`tapesKey`) y reutiliza intactas las referencias de objeto de las páginas que no han cambiado. Así, incluso un manual ilustrado de decenas de páginas responde con la agilidad de un editor de texto plano y sin parpadeos visuales al repintar la vista previa.

## El Árbol Virtual del Documento (VDT)

:index{term="mapa de origen"}El resultado final de la tubería es el **Árbol Virtual del Documento** (:index{term="VDT (árbol virtual del documento)"}VDT): una estructura inmutable de páginas, columnas, bloques, líneas, glifos medidos, figuras, tablas, adornos y coordenadas reales expresadas en milímetros y puntos. Cada línea conserva además un mapa de origen que apunta al carácter exacto del Markdown del que procede; gracias a ese mapa, un clic en cualquier palabra de la vista previa lleva el cursor del editor exactamente a ese punto.

El VDT no sabe nada de HTML, Canvas ni PDF. Esa independencia es lo que garantiza que todos los renderizadores —desde el previsualizador del navegador hasta el generador de PDF/X para imprenta y el libro 3D de Folio— pinten exactamente el mismo libro, sin desviaciones ni sorpresas al exportar. Al ser un objeto plano y serializable, también puede inspeccionarse en pruebas unitarias, almacenarse en caché o compararse página a página entre revisiones de Git para detectar regresiones visuales.

:::callout{type="syntax" title="Invocar el motor desde código"}
En cualquier aplicación JavaScript o TypeScript bastan cuatro líneas para componer un libro y generar un PDF idéntico al del Sandbox:

```js {title="componer.js"}
import { buildDocument } from 'postext';
import { renderPdf } from 'postext-pdf';

const vdt = await buildDocument(
  markdown,
  config,
);
const pdf = await renderPdf(vdt, config);
```
:::

## Inspeccionar y depurar la composición

:index{term="depuración (check --json)"}Uno de los grandes beneficios de tener un árbol virtual explícito es que puedes **inspeccionar cada decisión que tomó el motor**. Al ejecutar `postext check --json` o abrir el panel **Revisión** del Sandbox, Postext te señala con precisión de página y línea si una figura se desplazó, si un código desbordó su caja, si falta un glifo o si dos marcos se solapan.

Además, el VDT conserva métricas de convergencia (`converged: true`), costes tipográficos y rangos de origen en el Markdown, lo que permite incluir pruebas automáticas de maquetación en tu repositorio antes de publicar y bloquear cualquier compilación con desbordes o enlaces rotos.

:::callout{type="try"}
Abre el panel **Revisión** en el Sandbox y prueba a romper una referencia `:ref{id="…"}` en este capítulo: el motor localizará el fallo al instante y te devolverá a la línea exacta en un clic.
:::

Esa transparencia distingue a Postext de una caja negra: cada advertencia lleva su número de página, su categoría y su desplazamiento exacto en el Markdown, lo que permite automatizar auditorías de maquetación en integración continua igual que se ejecutan las pruebas unitarias del código. Si un cambio de texto o una traducción empuja una tabla fuera de sitio, deja una línea floja o descompensa un margen, el motor lo detecta antes de que llegue al lector o a la imprenta.

Con la tubería clara —Markdown, configuración, medición sin DOM, corte óptimo y árbol virtual—, en el capítulo siguiente aprenderás el vocabulario completo para redactar tus propios capítulos limpios, expresivos y reutilizables en cualquier formato.
