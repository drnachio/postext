:::part{number="V" title="Integración y desarrollo" palette="band=#4a3b7c"}
13. Integrar Postext en tu aplicación
14. Geometría, anclas, marcas y edición en página
15. Servidores, pipelines y paso a producción
:::

# Integrar Postext en tu aplicación {#integracion lead="Postext no es solo un editor visual ni una herramienta de terminal: es un núcleo modular en TypeScript pensado para incrustar páginas reales de libro dentro de gestores editoriales, aplicaciones de lectura, plataformas educativas y flujos de publicación." summary="Modelo Markdown y UTF-16, paquetes y entradas, carga de libros, Web Workers y postext-viewer"}

:index{term="integración!arquitectura y visor"}Hasta aquí hemos utilizado Postext como autores, diseñadores o técnicos de preimpresión. Sin embargo, muchos equipos construyen productos propios sobre el motor: un gestor de contenidos donde autores y correctores revisan galeradas en directo, una biblioteca digital donde cada lector subraya pasajes y conserva sus notas entre ediciones, o una plataforma docente que compone libros interactivos desde su base de datos.

Esta quinta parte está escrita para quienes desarrollan esos sistemas. En los próximos tres capítulos veremos cómo encajan los paquetes oficiales, cómo cargar libros y fuentes sin bloquear la interfaz, cómo traducir cualquier clic a posiciones exactas del texto y cómo desplegar en producción con garantías sólidas de rendimiento, memoria y seguridad desde el primer día de puesta en marcha en tu producto, sin sorpresas al escalar.

## Dos familias de producto y una frontera clara

Aunque existen aplicaciones muy diversas construidas sobre Postext, la mayoría responde a uno de estos dos escenarios:

- **Sistemas editoriales y de revisión.** Un CMS o plataforma de corrección donde varios perfiles redactan, comentan y aprueban libros. El equipo necesita previsualizar páginas reales, seleccionar una frase para dejar una observación o proponer un cambio entre líneas y reencontrar ese comentario tras reescribir el capítulo.
- **Aplicaciones de lectura y estudio.** Un lector digital, un portal educativo o una biblioteca que muestran libros ya cerrados. Sus lectores alternan entre una y dos páginas, subrayan pasajes en colores, mantienen un cuaderno lateral de notas y retoman la lectura donde la dejaron.

Ambos perfiles comparten exactamente los mismos paquetes porque la API mantiene una frontera de responsabilidad deliberadamente nítida, resumida en :ref{id="dev-integration-arch"}. **Postext se ocupa de la composición tipográfica, la geometría y el trazado; tu sistema conserva el control absoluto del negocio.**

No encontrarás usuarios, permisos, estados de aprobación ni hilos de comentarios dentro de ningún paquete oficial. Tu aplicación almacena sus registros en su propia base de datos y los traduce a cuatro primitivos que el motor sí comprende: un **rango** del Markdown, un **ancla** con contexto, una **anotación** visual y una **edición** de texto.

:::callout{type="concept" title="Dos reglas de oro del modelo de integración"}
**1. El Markdown es tu fuente de verdad.** Cada capítulo vive en tu almacenamiento junto a la configuración, las fuentes y los recursos. Toda respuesta del motor remite siempre a ese texto original.

**2. Los rangos son índices UTF-16 por capítulo.** Un rango tiene la forma `{ start, end }` con `end` excluido, contando desde cero e incluyendo el *frontmatter*. Así, `markdown.slice(start, end)` devuelve las palabras exactas. Guarda siempre el identificador del capítulo junto a cada rango.
:::

## Paquetes, puntos de entrada e instalación

El núcleo (`postext`) y el visor (`postext-viewer`) se publican de forma sincronizada en npm y en JSR (`@postext/postext` y `@postext/viewer`). Como el visor declara `postext` como dependencia entre pares, conviene instalar ambos juntos para garantizar que tu aplicación comparta **una única instancia** del motor en memoria.

Ese detalle resulta crucial: `postext` mantiene un registro de imágenes decodificadas, fuentes y cachés por instancia de módulo. Si un gestor de paquetes duplica el motor bajo dos rutas distintas, el visor no verá las imágenes registradas por tu código. Con npm o Bun usa los paquetes de npm; Deno y pnpm resuelven una sola copia desde JSR, y en *esm.sh* añade `?deps=postext@<versión>` a la importación del visor.

Cada paquete expone varios puntos de entrada para cargar solo lo necesario, resumidos en :ref{id="dev-entrypoints"}.

:::callout{type="syntax" title="Inicio mínimo con fuentes y visor"}
```js
import { buildDocumentWithFonts }
  from 'postext';
import { createViewer }
  from 'postext-viewer';

const cfg = {
  page: {
    width: { value: 120, unit: 'mm' },
    height: { value: 170, unit: 'mm' },
  },
};
const doc = await buildDocumentWithFonts(
  { markdown },
  cfg,
);
const view = createViewer(el, {
  document: doc,
  markdown,
});
```
:::

## Cargar libros, fuentes e imágenes

:index{term="VDT (árbol virtual del documento)"}Todas las consultas de geometría, marcas y renderizado parten del objeto `VDTDocument` devuelto por `buildDocument()`. Es una función síncrona y tolerante a incidencias: ante una referencia rota o una fuente ausente aplica un respaldo y registra el aviso en `doc.contentWarnings` con su tipo, página y posiciones en el Markdown.

Si trabajas con paquetes `.postext`, el módulo `postext/bundle` simplifica todo el ciclo. La llamada `openBundle()` abre el ZIP, aplica `migrateConfig()` si proviene de una versión antigua y devuelve capítulos, configuración, recursos, archivos e idioma. Después, `loadBundleFonts()` y `registerBundleImages()` preparan fuentes e imágenes, y `buildBundle()` maqueta todos los capítulos en secuencia. En sentido inverso, `createBundle()` empaqueta tus registros en un `.postext`.

### Fuentes listas antes de medir e imágenes

Al maquetar, Postext mide cada palabra con las variantes tipográficas cargadas en ese instante; si una fuente sigue descargándose, medirá con un respaldo del sistema y producirá saltos de línea erróneos. Usa `prepareFonts()` con una función `resolve` —que solo descarga las familias, pesos y bloques `unicode-range` empleados— o `buildDocumentWithFonts()`, que prepara las fuentes y repite la composición si descubre una variante faltante. Además, `onFontsChanged()` avisa si una variante llega después.

Con las imágenes bastan sus dimensiones declaradas durante la composición, pero al pintar en canvas hay que registrar cada archivo con `registerResourceImage()` o `registerSvgImage()`. Si una imagen termina de descargarse tras el primer pintado, basta llamar a `viewer.repaint()`.

### Encadenar capítulos y maquetar en un Web Worker

:index{term="Web Worker"}En un libro extenso evita recomponer todos los capítulos tras cada cambio: maqueta solo el capítulo activo pasándole el estado `continuation` (páginas previas, paridad y contadores) y el `outline` del libro (títulos e índices). Así mantiene sus folios y referencias sin pagar el coste de toda la obra.

Para que la interfaz nunca sufra bloqueos con capítulos largos, el módulo `postext/worker` ofrece `createLayoutWorker()`, que compone fuera del hilo principal con dos optimizaciones clave pensadas para libros extensos:

- **Caché por `cacheKey`:** guarda los ocho últimos capítulos maquetados para reabrir secciones al instante.
- **Cintas por `tapesKey`:** graba las medidas por párrafo y devuelve las mismas referencias de objeto para las páginas intactas, acelerando los repintados del visor.

Recuerda que un Web Worker no ve las fuentes cargadas en la página principal: transfiere las variantes con `prepareFonts()` o `registerFonts()` del propio worker. Las imágenes solo intervienen al pintar y nunca necesitan enviarse al worker.

:::callout{type="note" title="No normalices el Markdown al vuelo"}
Todos los índices cuentan unidades UTF-16 sobre la cadena exacta entregada al motor, incluidos los retornos `\r` y caracteres fuera del plano básico (dos posiciones). Si tu backend altera saltos de línea o aplica normalización Unicode al guardar, desplazará las anclas: normaliza una sola vez al importar.
:::

## El visor de páginas (`postext-viewer`)

El paquete `postext-viewer` monta una vista desplazable y accesible sobre cualquier contenedor HTML con altura explícita (como `height: 80vh`, o `flex: 1; min-height: 0` en Flex o Grid). Para que un libro de seiscientas páginas consuma la misma memoria que un capítulo breve, solo mantiene pintadas las páginas visibles más un margen `overscan` por arriba y por abajo (dos por defecto), liberando los canvas al salir de esa ventana.

Las opciones habituales se cambian en caliente con `setOptions()` sin reiniciar el visor: `zoom` (`'fit-width'`, `'fit-page'` o numérico), `trim: true` (oculta sangrados y marcas conservando las coordenadas), `spread: 'facing'` (dobles páginas enfrentadas según la encuadernación) y `labels` (etiquetas accesibles en tu idioma).

Al llegar una nueva composición, `setDocument()` compara el documento página a página: las hojas intactas no parpadean ni desmontan capas, mientras las modificadas se pintan en un canvas auxiliar y se intercambian sin mover la vista.

### Eventos, capas personalizadas y frameworks

Suscribiéndote con `viewer.on()` recibes cada interacción traducida a rangos del Markdown. Distingue los dos eventos de selección: `selectionchange` se emite mientras el usuario arrastra (ideal para activar botones) y `select` una sola vez al soltar el puntero o hacer doble clic (ideal para abrir un menú o formulario). Con `controlledSelection: true` o `preventDefault()` en `selectionrequest` puedes filtrar cualquier selección. Otros eventos clave son `click`, `hover`, `annotationclick`, `pagechange`, `zoomchange` y `documentchange`.

Con `addLayer()` puedes superponer sobre cada página trazados propios en canvas (`paint`) o nodos DOM (`mount` y `update`) que nacen y se desmontan al ritmo de la ventana pintada. Para React, `postext-viewer/react` ofrece `<PostextViewer>`, que sincroniza props y eventos sin reconstruir la instancia; en Vue, Svelte o Angular basta montarlo sobre el nodo del DOM y llamar a `destroy()` al desmontar.

## Aplicaciones de lectura y estudio

Quien construye un lector electrónico o una plataforma de estudio aplica las mismas piezas en tres patrones directos:

1. **Ajuste a palabras completas.** Al recibir `select`, amplía el rango mediante `wordRangeAt()` —compatible con chino y japonés— y filtra los eventos con `source === 'api'` para evitar rebotes al actualizar la selección.
2. **Barra flotante y cuaderno.** Usa `rangeRects()` junto a `pageToClient()` para situar una barra de colores sobre el pasaje, recolocándola en `scroll` y `zoomchange`. Desde el panel lateral, `revealAnnotation()` centra cada nota y `pageLabel` entrega el folio real (incluidos números romanos).
3. **Punto de lectura estable.** En una edición fija basta guardar `scrollPosition` (`pageIndex` y `fraction`). Si debe sobrevivir a ediciones corregidas, combina `caretNear()` con un ancla vacía y recupéralo con `revealOffset()`.

Si tu producto ya renderiza páginas propias, el capítulo siguiente detalla la geometría, las anclas, las marcas y la edición directa.
