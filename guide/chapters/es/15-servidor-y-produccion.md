# Servidores, pipelines y paso a producción {#servidor-produccion lead="El mismo motor que compone páginas en el navegador corre sin cambios en Node, Bun, Deno y pipelines de integración continua. Antes de llevar tu integración a usuarios reales, conviene dominar la ejecución en servidor y cinco frentes clave de producción." summary="Ejecución en Node con Skia, imágenes anotadas, CI/CD, rendimiento, memoria, CSP y diagnóstico"}

:index{term="integración!servidor y CSP"}Una integración editorial rara vez termina en la pantalla del navegador. Tarde o temprano tu plataforma necesitará generar miniaturas con marcas de revisión para enviar por correo, compilar PDFs nocturnos de un catálogo entero, bloquear un despliegue si un capítulo tiene un error de contraste o servir libros pesados a miles de lectores en dispositivos con memoria ajustada.

En este último capítulo cerramos el círculo técnico: primero veremos cómo ejecutar Postext en servidor y en integración continua con resultados idénticos al visor, y después repasaremos la lista completa de comprobación de producción sobre velocidad, memoria, políticas CSP y diagnóstico práctico.

## Postext fuera del navegador: Node y CLI

Tal como resume :ref{id="dev-server-prod"}, dispones de dos vías complementarias para automatizar Postext en servidor, ambas capaces de reproducir exactamente los mismos cortes de línea y folios que el visor web:

- **Bibliotecas en Node, Bun o Deno.** Los paquetes principales (`postext`, `postext/annotate`, `postext-pdf`, `postext-epub`, `postext/word` y `postext-idml`) funcionan en servidor en cuanto proporcionas un lienzo `OffscreenCanvas` compatible. Es la opción ideal cuando un script consulta comentarios en tu base de datos para pintar pruebas anotadas o exportaciones a medida.
- **La línea de comandos (`postext`) y sus SDKs.** El binario autónomo incluye el motor, todos los exportadores, Skia y las fuentes por defecto. Admite salida estructurada `--json` y cuenta con envoltorios oficiales para Python (`pip install postext`) y Rust (`cargo add postext`).

### Configurar Node con `@napi-rs/canvas`

Para medir los glifos fuera del navegador basta registrar `@napi-rs/canvas` (basado en Skia, el mismo motor gráfico de la CLI) antes del primer `buildDocument()`. Cuida cuatro detalles clave para que las medidas coincidan exactamente con el navegador:

1. **Aísla las fuentes del sistema.** Arranca el proceso con la variable `DISABLE_SYSTEM_FONTS_LOAD=1` activa al importar el módulo. Así Skia medirá únicamente con las fuentes registradas mediante `GlobalFonts.register()`, evitando cortes distintos entre servidores.
2. **Descomprime WOFF2 a SFNT.** Skia lee archivos TrueType y OpenType; si las fuentes de un `.postext` vienen en `.woff2`, descomprímelas antes con `decompressWoff2()` de `postext-pdf`.
3. **Congela rasgos OpenType en estilos de cifras.** Como Skia no aplica rasgos dinámicamente, genera la variante con `freezeFontFeatures()` y regístrala bajo su nombre virtual.
4. **Registra imágenes y pinta en canvas explícito.** Decodifica cada imagen con `loadImage()`, regístrala mediante `registerResourceImage()` y pinta sobre tu propio canvas con `renderPageToCanvas()`.

:::callout{type="syntax" title="Arranque reproducible en Node con Skia"}
```js
import {
  createCanvas, Path2D,
  DOMMatrix, ImageData,
} from '@napi-rs/canvas';

globalThis.OffscreenCanvas = class {
  constructor(w, h) {
    return createCanvas(
      Math.max(1, Math.ceil(w)),
      Math.max(1, Math.ceil(h)),
    );
  }
};
globalThis.Path2D ??= Path2D;
globalThis.DOMMatrix ??= DOMMatrix;
globalThis.ImageData ??= ImageData;
```
:::

### Imágenes anotadas, informes y validación en CI/CD

Una vez cargado el libro en Node, generar pruebas anotadas repite el flujo del navegador: resuelves cada ancla con `resolveAnchor()`, calculas las formas con `layoutAnnotations()`, pintas cada página con `renderPageToCanvas()` y trazas las marcas con `paintAnnotations()` antes de guardar cada PNG. Si ya tienes páginas limpias cacheadas, superpón `annotationsSvg()` en un informe HTML —o reúne los PNG anotados con `pdf-lib` para entregar un PDF de comentarios—.

En integración continua, la orden `postext check --strict --json` actúa como puerta de calidad: devuelve página y rango de cada aviso y falla ante errores de contraste, desbordamiento o marcos solapados. Para reunir capítulos paralelos, `postext join` (o `joinBundleFiles()`) genera un único paquete ordenado.

## Presupuesto de rendimiento y arquitectura fluida

Las pruebas automatizadas del repositorio en Chrome sobre Apple M4 permiten dimensionar tu arquitectura con cifras reales, resumidas en :ref{id="dev-perf-budgets"}. Un capítulo de veintisiete páginas repinta una hoja cambiada en **1,1 ms** y procesa `setDocument()` en **0,7 ms**, mientras la maquetación completa en worker escala con la extensión del capítulo (20 ms en 5 páginas; 83–110 ms en 39).

Estas cifras se traducen en cinco reglas prácticas que marcan la diferencia en producción:

- **Maqueta solo el capítulo activo.** Pasa `continuation` y `outline` del libro para mantener folios y referencias sin recomponer toda la obra ni añadir una pasada extra de índice tras cada tecla.
- **Mueve la composición a un Web Worker.** Usa `createLayoutWorker()` con un `tapesKey` estable por capítulo y reutiliza la referencia de `config` entre renderizados para no repetir su resolución.
- **Evita animaciones continuas al escribir.** Un bucle `requestAnimationFrame` o una animación CSS constante hace que Chrome retenga mensajes del worker hasta el siguiente fotograma, cuadruplicando la latencia de Intro.
- **Actualiza tu DOM en `layout`, no en `change`.** Modificar nodos en `change` roba entre 5 y 10 ms por tecla; hacerlo en `layout` coincide con el fotograma de pintado sin coste extra.
- **Habilita WebAssembly en tu CSP.** Sin `'wasm-unsafe-eval'`, Knuth–Plass cae al respaldo TypeScript: el resultado visual es idéntico, pero tarda en torno a un 15 % más.

## Memoria controlada en cualquier dispositivo

El visor mantiene pintadas únicamente las páginas visibles más `2 * overscan` páginas adyacentes. Cada hoja activa usa dos canvas a resolución física (`devicePixelRatio`) a cuatro bytes por píxel: una página de 800 × 1130 px en pantalla 2× ocupa unos 29 MB, y seis páginas (`overscan: 2`) rondan los 170 MB —creciendo con el cuadrado del zoom—. Así, un volumen de seiscientas páginas consume igual que un capítulo de seis. En dispositivos con poca RAM aplica cuatro hábitos:

1. **Ajusta `overscan` y `maxZoom`:** bajar `overscan` a `1` o `0` (incluso en caliente con `setOptions()`) y acotar `maxZoom` (por defecto `8`) evita picos de memoria al ampliar.
2. **Libera las imágenes al cerrar.** Al cambiar de libro vacía la caché compartida de imágenes (tope de 256 MB) mediante `clearResourceImages()` o `unregisterResourceImage()` y revoca cada URL creada con `bundleImageUrl()`.
3. **Destruye instancias al salir:** invoca siempre `viewer.destroy()` y `worker.dispose()` al desmontar.
4. **Cuida servidores con poca RAM:** para libros muy largos en Node usa la CLI o procesa capítulo a capítulo.

## Seguridad, Markdown externo y política CSP

Cuando terceros suben o editan capítulos en Markdown, Postext ofrece cuatro protecciones de fábrica: el HTML incrustado (`<script>`, `<img onerror>`) se imprime como texto literal sin ejecutarse; las imágenes Markdown por URL remota se ignoran porque solo se pintan recursos registrados por `fileId`; únicamente se aceptan enlaces relativos y esquemas seguros (`http:`, `https:`, `mailto:`, `tel:`, `ftp:`), nunca `javascript:`; y `openBundle()` bloquea rutas que intenten escapar del ZIP (*path traversal*).

Por tu lado, acota el uso de CPU ante entradas externas: valida las propiedades permitidas en objetos `config`, limita el tamaño de los capítulos, maqueta siempre en un worker y pasa un `AbortSignal` en `signal` para cancelar compilaciones lentas.

En cuanto a la **política de seguridad de contenidos (CSP)**, el visor solo añade un `<style>` inicial y asigna sus textos accesibles con `textContent`. Si tu política bloquea estilos en línea, pasa tu `nonce` o bien desactiva la inyección (`injectStyles: false`) sirviendo la hoja estática `postext-viewer/styles.css`. La :ref{id="dev-csp-rules"} resume las directivas necesarias.

## Accesibilidad, versiones y diagnóstico rápido

El visor nace preparado para lectores de pantalla y teclado: anuncia cada folio y cada anotación como botón enfocable en el orden de tabulación, adapta las flechas a escritura RTL y vertical, y traduce todas sus cadenas mediante `labels`. Tu aplicación completa el conjunto asegurando contraste suficiente en los colores personalizados de marca y avisos claros para notas ambiguas o huérfanas.

En cuanto a **versiones**, `postext` y `postext-viewer` avanzan juntos bajo versionado semántico y `migrateConfig()` actualiza ajustes antiguos según `CONFIG_VERSION`. Si un catálogo publicado debe conservar su paginación histórica sin variaciones al actualizar dependencias, fija ambas versiones exactas y añade pruebas extremo a extremo en Chrome (`e2e/keys.mjs`) dentro de tu integración continua. Comprobar los tiempos reales y las capturas de referencia sobre tus propios capítulos evita regresiones silenciosas de rendimiento o paginación antes de cada despliegue en producción o actualización mayor.

:::callout{type="concept" title="Diagnóstico rápido de fallos habituales"}
- **Visor en blanco de altura cero:** falta altura explícita en el contenedor (o `min-height: 0` en Flex/Grid).
- **Imágenes como recuadros grises:** falta `registerResourceImage()` antes de pintar, o hay dos copias de `postext` en el bundle.
- **Cortes distintos al recargar o en Node:** fuentes no cargadas antes de maquetar (`prepareFonts` / `worker.prepareFonts`), o falta `DISABLE_SYSTEM_FONTS_LOAD=1`.
- **Anclas desplazadas tras guardar:** el backend cambió saltos de línea o normalizó Unicode tras crearlas.
:::

## El Recetario interactivo para desarrolladores

En **postext.dev/es/cookbook** encontrarás una colección de recetas breves y ejecutables en CodePen pensadas para probar cada pieza por separado antes de integrarla en tu producto: visor de libros completo, canvas propio sin el visor, selección traducida a rangos UTF-16, marcas de corrección en páginas latinas, RTL y verticales, capas SVG sobre imágenes estáticas, resolución de anclas tras una revisión, subrayador y cuaderno de lectura, y edición en vivo con uno o dos cursores simultáneos.

Cada receta muestra el código íntegro en JavaScript o TypeScript sin dependencias ocultas, y la referencia detallada de cada opción, método y evento vive en **postext.dev/es/docs/integration**.

### Tu hoja de ruta para lanzar a producción

Antes de activar tu integración frente a usuarios reales, repasa cuatro hitos breves: asegúrate de compartir una única instancia de `postext` entre tu aplicación y el visor, confirma que las fuentes se precargan antes de medir tanto en el navegador como en el worker (o en Node con `DISABLE_SYSTEM_FONTS_LOAD=1`), verifica tu política CSP con `nonce` o CSS estático y mide el consumo real de memoria en el dispositivo más modesto de tus lectores.

Con esta quinta parte completas el recorrido entero por Postext: del oficio tipográfico y las páginas compuestas hasta su integración en aplicaciones web, servidores y pipelines de publicación. Todo el ecosistema —código fuente, documentación, recetario en CodePen y esta misma guía— vive bajo licencia abierta MIT en **postext.dev** y **github.com/drnachio/postext**.

:::paragraphs{style="signature"}
Proyecto Postext · postext.dev · Licencia MIT
:::
