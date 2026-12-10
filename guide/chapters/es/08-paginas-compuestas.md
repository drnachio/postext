:::part{number="III" title="Más allá del texto corrido" palette="band=#1f7a6d"}
8. Páginas compuestas: plantillas y marcos
9. Cómics, partituras y ejercicios interactivos
:::

# Páginas compuestas: plantillas y marcos {#composed lead="No todas las páginas son un río continuo de columnas. Los libros de texto, las fichas técnicas, las infografías y los catálogos se diseñan con marcos precisos donde cada pieza tiene su lugar. Postext guarda la estructura en una plantilla y las palabras en el Markdown." summary="Plantillas de página, marcos con nombre, cascada de desbordes, pliegos y mapas"}

En los capítulos anteriores hemos trabajado con páginas de **flujo continuo**: escribes párrafos y dejas que el motor los reparta por columnas y páginas una tras otra. Sin embargo, una enorme parte del mundo editorial funciona al revés. Piensa en una doble página de un libro de texto escolar, una ficha de consulta rápida, una infografía de revista o un catálogo de productos: primero se diseña la arquitectura visual de la página —una banda para el título, una retícula de tarjetas, una columna lateral de datos, un mapa con rótulos— y después se rellena cada espacio con su contenido.

Postext resuelve este mundo con las **páginas compuestas**:index{term="páginas compuestas"}, respetando la misma regla de oro que rige todo el motor: **en la plantilla no vive ninguna palabra**; las posiciones, tamaños y cajas viven en la configuración, mientras que el texto, las figuras y los rótulos viven siempre en el Markdown de cada capítulo del libro.

## Plantillas de página, marcos y grupos

:index{term="plantillas de página"}Una **plantilla de página** se define bajo `pageTemplates` en la configuración y actúa como el plano arquitectónico de un tipo de página (nunca de una página individual). Como ilustra :ref{id="composed-template-flow"}, cada plantilla reúne tres ingredientes:

1. **Marcos (`frames`):** rectángulos identificados por un nombre semántico (`title`, `lead`, `card`, `key`) con un ancho, una altura mínima o fija y un estilo tomado de los `calloutStyles` del libro. Así, si cambias el borde o la tipografía de la tarjeta en los estilos de recuadro, todas las páginas que usan esa plantilla se actualizan a la vez.
2. :index{term="marcos y retículas"}**Grupos y retículas (`groups`):** permiten apilar marcos en vertical, alinearlos en fila o repartir una serie de tarjetas en una **retícula (`grid`)** repetible (`repeat`). Si una tarjeta crece porque un texto traducido es más largo, los marcos situados debajo se desplazan automáticamente con ella sin solaparse jamás.
3. **Decoración (`decoration`):** bandas de color, filetes, fondos geométricos y conectores vectoriales que se dibujan una vez que los marcos ocupan su tamaño final, de modo que una línea o un sombreado puede colgar del borde inferior de un marco variable y adaptarse solo a cualquier traducción o ampliación posterior del texto.

:index{term="herencia de plantillas (extends)"}Además, las plantillas admiten **herencia (`extends`)** y **variantes** para página par e impar: cuando dos tipos de página solo difieren en una columna o un fondo, la segunda hereda la primera y declara únicamente el cambio.

## Cómo se rellena una plantilla desde el Markdown

En el capítulo, una página compuesta se abre con cuatro dos puntos (`::::page{template="sheet"}`) y se cierra con otros cuatro (`::::`). Dentro del bloque, cada contenedor `:::frame{slot="…"}` envía su contenido al marco correspondiente, manteniendo el texto limpio y editable sin coordenadas manuales ni estilos incrustados:

:::callout{type="syntax" title="Anatomía de una página compuesta" placement="top"}
```markdown
::::page{template="sheet"}
## Postext en una página

Breve introducción en el marco de flujo.

:::frame{slot="card" label="Escribir"}
Markdown enriquecido y directivas.
:::

:::frame{slot="key" label="Atajos"}
Pulsa :chip[Cmd+K] para buscar.
:::
::::
```
:::

Un detalle crucial para la accesibilidad: el orden en que los lectores de pantalla, el PDF/UA y el EPUB fluido recorren la página es el **orden en que aparecen los bloques en el Markdown**, no el orden en que se pintan las cajas en pantalla. Así la lectura digital conserva siempre el sentido lógico del autor.

## Qué ocurre cuando el texto no cabe

:index{term="cascada de desborde"}En la edición real —y especialmente al traducir a idiomas más extensos— un texto casi nunca encaja a la primera en un marco cerrado. En lugar de cortar palabras a ciegas o pisar la caja de al lado, Postext ejecuta la **cascada de cuatro pasos** que muestra :ref{id="overflow-cascade"} y se detiene en el primero que resuelve el problema:

1. **Crece y empuja:** si el marco tiene altura automática, se alarga y empuja ordenadamente a los marcos que dependen de él.
2. **Cede espacio flexible:** los marcos marcados como compresibles ceden margen o espacio interno para absorber el exceso.
3. **Ajuste fino (`fit`):** si el marco lo autoriza, el motor ciñe discretamente el texto o la imagen dentro de los límites tipográficos permitidos.
4. **Continuación y aviso:** si nada basta, el texto fluye automáticamente hacia un marco enlazado o hacia una página de continuación (con aviso automático del estilo *Continúa en la página…*) y registra el incidente en el panel **Revisión** con un **registro de recomposición** que explica cada desplazamiento realizado.

## Pliegos, conectores y mapas rotulados

Las páginas compuestas no se detienen en una sola hoja:

- :index{term="pliegos a doble página"}**Pliegos a doble página:** una plantilla puede abarcar dos páginas enfrentadas como una única superficie continua para líneas del tiempo, mapas panorámicos o aperturas de revista, controlando qué elementos pueden cruzar el pliegue y cuáles deben respetar el medianil.
- :index{term="conectores dinámicos"}**Conectores dinámicos (`connectors`):** líneas rectas, codos ortogonales o árboles que enlazan dos marcos —o un marco con un punto concreto de una fotografía— y permanecen enganchados aunque el texto haga crecer las cajas.
- :index{term="mapas rotulados"}**Mapas y diagramas con rótulos vivos (`:::figure` + `::label`):** la ilustración se guarda sin texto y cada nombre geográfico o pieza anatómica se escribe en el Markdown anclada a coordenadas normalizadas de la imagen, con líneas guía y detección automática de solapamientos. Traducir un mapa entero consiste simplemente en traducir sus líneas `::label`, sin volver a abrir ningún editor vectorial.

## Editar plantillas visualmente en el Sandbox

Aunque puedes escribir una plantilla en código o generarla con un script, el Sandbox incluye un **modo Diseño** interactivo: al activarlo sobre una página compuesta aparecen la retícula, los márgenes y los límites de cada marco. Puedes seleccionar una caja, moverla o redimensionarla con el ratón mientras sus coordenadas se guardan en milímetros, y elegir si el cambio se aplica a todas las páginas que comparten esa plantilla o si crea una variante heredada solo para la página actual.

La página siguiente es un ejemplo real: está compuesta con la plantilla `sheet` definida en la configuración de esta misma guía y rellenada directamente desde las últimas líneas de este capítulo.

## Pruebas de estrés (+30 %) y verificación automática

En proyectos con decenas de páginas compuestas —como un libro de texto de ciencias o un catálogo multilingüe— conviene comprobar que ningún marco se solapa ni se desborda cuando el texto se edita o se traduce a un idioma más largo.

El ecosistema de Postext automatiza esta auditoría con cuatro comprobaciones específicas integradas en `postext check` y en el script `composed_check.py`:

- :index{term="desbordes (frameOverflow)"}**`frameOverflow` y `frameCovered`:** señalan al instante si un marco desborda su espacio o si una caja queda parcialmente cubierta por otra (indicando en milímetros exactos cuánto conviene moverla).
- **`labelOverlap` y `labelOverflow`:** verifican en cada idioma que los rótulos de mapas y diagramas no se pisen entre sí ni salgan del área de la ilustración.
- :index{term="prueba de estrés (--stress)"}**Orden de lectura y prueba de estrés (`--stress 1.3`):** comprueban que el HTML y el PDF etiquetado sigan exactamente el orden del Markdown y simulan un alargamiento del 30 % en todos los textos para detectar fragilidades antes de traducir.

:::callout{type="try"}
Pasa a la página siguiente (*Postext en una página*), activa el modo **Diseño** en la vista previa del Sandbox y selecciona cualquiera de las seis tarjetas. Comprueba cómo puedes inspeccionar la retícula de 3 columnas y editar el texto de una tarjeta en el panel **Texto** viendo la ficha adaptarse al momento.
:::

## Cuándo elegir flujo continuo o página compuesta

Puedes mezclar ambos modelos en el mismo libro sin fricciones: usa **flujo continuo** para capítulos narrativos, ensayos y explicaciones extensas donde el texto puede repartirse libremente entre páginas, y reserva las **páginas compuestas** (`::::page`) para láminas de apertura, fichas técnicas, infografías, mapas rotulados o páginas de repaso escolar cuya arquitectura espacial forma parte del mensaje.

Una buena regla práctica es preguntarte si un lector perdería comprensión si dos cajas quedaran separadas en hojas distintas. Si la respuesta es afirmativa, una plantilla con marcos y retículas protege esa relación visual frente a ediciones futuras y traducciones más extensas, manteniendo al mismo tiempo intactas la tipografía, la paleta viva y el orden de lectura accesible del resto de la obra.

En la página impar de enfrente verás el resultado real: la plantilla `sheet` definida en la configuración de esta guía compone las seis tarjetas y la banda inferior directamente a partir del Markdown que cierra este capítulo.

::::page{template="sheet"}

## Postext en una página

Un libro en Postext nace de dos piezas separadas: contenido limpio en Markdown enriquecido y un diseño declarativo en configuración. Cambia cualquiera de las dos y todas las páginas, referencias e índices se recomponen en una fracción de segundo.

:::frame{slot="card" label="1 · Escribir"}
Redacta en **Markdown enriquecido** en tu editor o en el panel *Texto* del Sandbox.

Usa títulos semánticos (`#`, `##`), citas `:ref` para figuras y tablas, recuadros `:::callout`, notas `[^1]`, fórmulas `$…$`, código, cómics `:::strip`, partituras `abc` y ejercicios `:::exercise`.

El texto nunca declara milímetros: solo expresa significado.
:::

:::frame{slot="card" label="2 · Diseñar"}
Describe la estética del libro en la **configuración** o en los paneles de *Diseño*.

Controla formato, márgenes espejo, rejilla de línea base, columnas, fuentes, tintas planas, capitulares, portadillas de parte, recuadros y plantillas de páginas compuestas.

Guarda cualquier estilo como diseño reutilizable para toda una colección.
:::

:::frame{slot="card" label="3 · Componer"}
El motor analiza el texto, mide sobre **canvas sin tocar el DOM** (300–600× más rápido) y corta párrafos enteros en WebAssembly con **Knuth–Plass**.

Siete pasadas en bucle equilibran columnas, evitan huérfanas, viudas y líneas cortas, colocan flotantes tras su cita y crean el **Árbol Virtual del Documento (VDT)**.
:::

:::frame{slot="card" label="4 · Revisar"}
El panel **Revisión** y `postext check` auditan todo el libro mientras escribes.

Detectan citas rotas, contraste insuficiente (WCAG AA/AAA), fotos bajo 300 ppp, glifos ausentes, desbordes en marcos y texto colado en la configuración.

Un clic en cada aviso te lleva a la línea exacta del Markdown.
:::

:::frame{slot="card" label="5 · Publicar"}
De un único cálculo nacen **cinco salidas** siempre sincronizadas:

- **Canvas y Folio 3D:** vista viva y libro físico con papel real.
- **HTML:** lectura web con vídeos y ejercicios interactivos.
- **PDF y PDF/X:** documento PDF/UA o pliegos CMYK de imprenta.
- **EPUB 3 y SCORM:** libro fijo o fluido y cursos en Moodle.
:::

:::frame{slot="card" label="6 · Automatizar"}
El proyecto entero viaja en un único archivo abierto **`.postext`** con capítulos, configuración, recursos y fuentes.

Compila con `postext build --watch`, intercambia con **Word (`.docx`)** e **InDesign (`.idml`)**, incrusta el visor React o adapta libros con agentes IA mediante **WebMCP** y `postext-port`.
:::

:::frame{slot="key" label="Atajos y pista de lectura"}
Esta ficha completa es una **página compuesta real** (`::::page{template="sheet"}`): su banda superior, la retícula de 3×2 tarjetas y esta banda viven en la plantilla `sheet`, y las palabras en el Markdown del capítulo 8. En el Sandbox, pulsa :chip[Cmd+F] / :chip[Ctrl+F] para buscar, :chip[Cmd+Z] para deshacer y :chip[Esc] para cerrar diálogos.
:::

::::
