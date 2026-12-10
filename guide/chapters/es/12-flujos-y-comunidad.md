# Flujos profesionales, automatización y comunidad {#tools lead="El Sandbox es solo una puerta de entrada. Alrededor del motor conviven un formato de archivo abierto, una línea de comandos veloz, pasarelas de ida y vuelta con Word e InDesign, agentes de inteligencia artificial y una comunidad abierta bajo licencia MIT." summary="Archivo .postext, CLI, Word e InDesign, WebMCP, skill postext-port y hoja de ruta"}

:index{term="WebMCP"}Cuando un equipo editorial o un estudio técnico adopta Postext en producción, necesita integrarlo en su rutina real: control de versiones en Git, autores que entregan borradores en Word, diseñadores que retocan acabados en InDesign, servidores de integración continua que publican un PDF en cada *commit* y asistentes de IA capaces de migrar catálogos enteros sin romper las reglas tipográficas.

## Un libro entero en un solo archivo: `.postext`

El centro de todo el ecosistema es el paquete **`.postext`**:index{term="formato de archivo (.postext)"}, cuya estructura y conexiones resume :ref{id="bundle-ecosystem"}. En realidad se trata de un archivo ZIP abierto, transparente y fácil de inspeccionar, compuesto por cuatro piezas ordenadas:

- **`preset.json`:** el manifiesto que guarda los metadatos, la configuración compartida, las capas por idioma, las tablas y la lista ordenada de capítulos, recursos y fuentes.
- **`chapters/<idioma>/*.md`:** los capítulos en texto plano Markdown, perfectos para revisarlos con `git diff` y editarlos en paralelo.
- **`resources/`:** diagramas SVG, fotografías, pósteres de vídeo y másteres PDF de impresión.
- **`fonts/` y `cover.md`:** las tipografías incrustadas (`.woff2`, `.ttf` u `.otf`) y los textos de contracubierta y lomo que alimentan la cubierta de imprenta y la vista Folio 3D.

Un mismo archivo `.postext` se abre directamente en el Sandbox web, se compila desde terminal, se carga desde código con `openBundle()` y se comparte por correo o repositorio sin enlaces rotos ni fuentes perdidas.

## La línea de comandos (`postext`) y el modo vigilancia

:index{term="línea de comandos (postext)"}Para automatizar publicaciones o trabajar desde tu editor favorito (VS Code, Neovim, Cursor o Antigravity), Postext ofrece un **ejecutable autónomo multiplataforma** (`postext`, disponible también vía `npx postext-cli`). No depende de ningún navegador instalado: ejecuta el motor completo y genera imágenes, PDF/X, EPUB 3, HTML, DOCX o IDML en segundos.

:index{term="modo vigilancia (--watch)"}La :ref{id="cli-commands"} reúne las órdenes esenciales. Destaca especialmente el modo **`--watch`**: mantiene cargados el motor y las fuentes en memoria y, cada vez que guardas un capítulo o regeneras `preset.json`, recompone el libro entero en menos de un segundo y escribe los JPEG de las páginas que estás revisando junto con todos los avisos de `check`, listo para iterar con agilidad sin cambiar de ventana ni perder tu posición.

:::callout{type="syntax" title="Flujo rápido desde la terminal"}
```bash
# 1. Audita avisos en el libro entero
postext check mi-libro/ --locale es

# 2. Maqueta en vivo (páginas 6 a 9)
postext build mi-libro/ --pages 6-9 \
  --images /tmp/p --watch

# 3. Exporta PDF/X y EPUB 3 fluido
postext pdf mi-libro/ --pdfx -o imp.pdf
postext epub mi-libro/ --reflow -o lb.epub
```
:::

## Convivencia con Word (`.docx`) e InDesign (`.idml`)

Nadie migra una editorial de la noche a la mañana. Por eso Postext dialoga en los dos sentidos con los formatos más habituales del sector:

- :index{term="Word (.docx)"}**Microsoft Word (`.docx`):** importa borradores respetando títulos, énfasis, notas al pie, listas, imágenes y tablas sin perder la estructura semántica. En sentido inverso, `postext docx` genera un documento de Word con estilos reales y limpios para que un corrector trabaje con control de cambios y sus correcciones vuelvan luego al proyecto.
- :index{term="InDesign (.idml)"}**Adobe InDesign (`.idml`):** `postext idml` exporta el libro completo con sus páginas maestras, rejillas, estilos de párrafo y carácter, marcos enlazados, imágenes y fuentes —pudiendo conservar exactamente los cortes de línea de Postext (`--lines keep`) o dejarlos fluir al compositor de InDesign (`--lines reflow`)—. Y en dirección contraria, `postext import-idml` analiza un paquete de InDesign y genera un inventario fiel de estilos, historias, tintas planas y recursos para planificar su paso limpio a Postext sin arrastrar marcos manuales.

Este puente bidireccional evita elegir entre un mundo y otro: tu equipo puede redactar y revisar en Markdown o Word, maquetar automáticamente con Postext y abrir el `.idml` en un estudio solo si un cliente pide retoques específicos.

## Agentes de IA: WebMCP y el skill `postext-port`

:index{term="skill postext-port"}Postext está diseñado desde su origen para colaborar con agentes de inteligencia artificial de dos maneras complementarias:

1. **WebMCP en el Sandbox:** cuando abres el Sandbox en un navegador compatible, el editor expone herramientas estructuradas para que un asistente pueda inspeccionar capítulos, corregir avisos del panel Revisión, ajustar parámetros de diseño o comprobar páginas compuestas en tiempo real, siempre con historial de deshacer y confirmación antes de cualquier acción destructiva.
2. **El skill `postext-port`:** un conjunto abierto de guías, scripts de medición y validadores automáticos (`lint_project.py`, `composed_check.py`, `port_audit.py`) que enseña a cualquier agente a convertir un PDF, un archivo de Word o un paquete de InDesign en un proyecto Postext limpio, verificando cada página renderizada frente al original y garantizando que ningún texto acabe escondido en la configuración. El :ref{id="skill-tutorial"} muestra este flujo trabajando sobre un libro real.

## Hoja de ruta, valores y licencia abierta

Postext avanza en cuatro grandes fases resumidas en :ref{id="development-phases"}. El núcleo de composición, el formato enriquecido, el soporte multilingüe en cinco escrituras, las páginas compuestas, los cómics, las partituras, los ejercicios, la preimpresión PDF/X y la vista 3D Folio ya funcionan en producción. Lo que viene a continuación —notas marginales sincronizadas, texto a ambos lados de una figura central y edición colaborativa— se diseña y discute abiertamente en **github.com/drnachio/postext**.

El proyecto se rige por tres principios claros: **fidelidad al oficio tipográfico** antes que atajos rápidos, **legibilidad del formato y del código** para que cualquier libro siga abriéndose dentro de veinte años, y **apertura total bajo licencia MIT**, permitiendo usar, adaptar e integrar Postext libremente en proyectos personales, editoriales comerciales o plataformas educativas. Si quieres contribuir, puedes abrir un *issue* con un caso tipográfico difícil, compartir un diseño o mejorar esta misma guía.

## Tu lista de primeros pasos para crear hoy tu primer libro

Si quieres pasar de la lectura a la práctica en menos de diez minutos, sigue este recorrido probado:

1. **Abre el Sandbox en postext.dev** y crea un proyecto nuevo o parte de esta guía para experimentar sin miedo (siempre puedes restaurar el original).
2. **Elige un diseño base** (*Novela*, *Manual* o *Revista*) y ajusta tres constantes clave: tamaño de página, número de columnas y tu paleta de dos o tres colores.
3. **Escribe o importa un primer capítulo** en Markdown enriquecido (o arrastra un `.docx` existente) aplicando títulos jerárquicos, una figura citada con `:ref` y un recuadro `:::callout`.
4. **Inspecciona el libro completo en Canvas y Folio 3D:** revisa cada doble página a vista de pliego, comprueba el panel **Revisión** hasta dejarlo en cero avisos y verifica contraste y resolución.
5. **Exporta y guarda tu `.postext`:** descarga tu PDF listo para imprenta, tu EPUB 3 y el paquete abierto `.postext` para archivarlo en Git o compartirlo con tu equipo.

## Dónde aporta más valor la comunidad

Postext crece gracias a perfiles muy distintos, y no hace falta escribir código para contribuir:

- **Tipógrafos y diseñadores editoriales:** compartiendo reglas tradicionales de otros idiomas, pruebas de libros reales, presets de colección y propuestas para afinar el equilibrio de páginas y tablas.
- **Editores y docentes:** documentando necesidades reales de libros de texto, cómics, partituras y cursos SCORM, o probando traducciones de la interfaz y de la documentación.
- **Desarrolladores:** resolviendo *issues* etiquetados como `good first issue`, mejorando los adaptadores de Word/InDesign, aportando pruebas de regresión visual o creando integraciones con plataformas web y herramientas de publicación.

Cada aportación cuenta porque el diseño tipográfico vive en los detalles reales: un signo de puntuación, una lengua nueva o una colección exigente siempre revelan mejoras útiles para toda la comunidad. Incluso compartir un pequeño fragmento que reproduce un caso extremo en un *issue* ayuda a reforzar la batería de pruebas de regresión visual y beneficia a miles de publicaciones.

:::callout{type="concept" title="Un formato pensado para durar décadas"}
Un libro en Postext es texto plano legible por humanos, JSON abierto e imágenes estándar dentro de un ZIP sin cifrado ni dependencias propietarias. Pase lo que pase con el software dentro de veinte años, tus libros seguirán siendo tuyos y podrás abrirlos, leerlos, versionarlos en Git y volver a componerlos sin depender de nadie.
:::

## Recursos oficiales para seguir profundizando

- **Documentación y recetario:** **postext.dev/es/docs** reúne la referencia completa de configuración, páginas compuestas, CJK/árabe, guías de integración y decenas de recetas listas para copiar en tus proyectos.
- **Repositorio y descargas:** en **github.com/drnachio/postext** encontrarás el código fuente MIT, los ejecutables de la línea de comandos, las notas de cada versión y los foros de la comunidad.
- **Presets de muestra:** en el panel **Libros** del Sandbox puedes abrir novelas clásicas, manuales científicos, revistas, cómics y libros en árabe, chino y japonés para estudiar su configuración real y reutilizar cualquier técnica en tus propias obras.
- **Guías de migración:** tanto el comando `postext import-idml` como el skill `postext-port` incluyen ejemplos comentados paso a paso para trasladar colecciones existentes sin perder su identidad editorial.

Con esto tienes todas las piezas para escribir, diseñar, revisar y publicar tu primer libro con criterio editorial. Abre el Sandbox, importa un borrador existente o empieza un capítulo en blanco y deja que el motor componga tu primer pliego completo al instante.

Y si tu objetivo es ir un paso más allá e incrustar páginas vivas, anotaciones o edición directa dentro de tu propia aplicación web o servidor, la Parte V te guía paso a paso por toda la API de integración, el visor `postext-viewer`, la geometría UTF-16 y el despliegue en producción con garantías reales de rendimiento y seguridad.
