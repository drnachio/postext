:::part{number="IV" title="De la pantalla a la imprenta" palette="band=#c0452f"}
10. El Sandbox y las salidas digitales
11. Preimpresión, acabados y el libro en 3D
12. Flujos profesionales, automatización y comunidad
:::

# El Sandbox y las salidas digitales {#output lead="El Sandbox reúne en una sola ventana el manuscrito, el diseño y seis vistas previas vivas. Desde ese mismo árbol geométrico nacen las salidas digitales de Postext: Canvas interactivo, HTML accesible, PDF etiquetado con formularios y EPUB 3." summary="Interfaz del Sandbox, las seis vistas, Canvas, HTML, PDF/UA y EPUB 3"}

Aunque Postext es un motor programable que puede integrarse en cualquier aplicación o ejecutarse en un servidor, la forma más intuitiva de aprenderlo y diseñar un libro es el **Sandbox**:index{term="Sandbox"} en **postext.dev**. No requiere instalación ni cuenta de usuario: el motor corre por completo en tu navegador, los proyectos se guardan localmente en tu equipo y cada cambio se refleja al instante en la página real.

En esta cuarta parte pasamos de la composición pura a la entrega final. Empezamos recorriendo el entorno interactivo del Sandbox y las cuatro salidas digitales que nacen del mismo árbol virtual —Canvas, HTML accesible, PDF/UA con formularios y EPUB 3 fijo o fluido—, antes de abordar la preimpresión profesional en imprenta.

## Un recorrido visual por el Sandbox

Como muestra :ref{id="sandbox-ui"}, la interfaz se articula alrededor de tres áreas sincronizadas entre sí:

- **Barra de actividad (izquierda):** concentra siete paneles especializados —**Libros** (gestión de proyectos, presets de ejemplo e importación de archivos `.postext`, `.docx` e `.idml`), **Capítulos** (estructura y reordenación), **Texto** (editor Markdown con barra de herramientas, búsqueda global y deshacer por capítulo), **Diseño** (más de quinientos parámetros agrupados y filtrables), **Recursos** (figuras, tablas, zonas seguras y fuentes), **Revisión** (auditoría continua con salto directo a cada aviso) y **Exportar** (descarga de salidas y enlaces compartibles)—.
- **Editor sincronizado (centro-izquierda):** resalta la sintaxis de Postext, indica el capítulo activo y recuerda el cursor en cada archivo. Un clic sobre cualquier línea de la vista previa sitúa inmediatamente el cursor del editor en esa frase exacta.
- **Visor con seis pestañas (derecha):** permite alternar en un clic entre **Canvas**, **PDF**, **Folio 3D**, **HTML**, **EPUB 3** y **SCORM** sin abandonar el capítulo que estás editando.

El Sandbox ofrece además dos modos de trabajo complementarios sobre el visor: el modo **Contenido** (editar palabras, cifras y referencias) y el modo **Diseño** (pulsar directamente un título, una cabecera, un recuadro o un marco de página compuesta para abrir sus ajustes o arrastrar su geometría en milímetros). También funciona en móviles y tabletas mediante paneles deslizantes para revisar borradores desde cualquier lugar.

:::callout{type="concept" title="Un componente incrustable en tu propia web" placement="top"}
:index{term="postext-sandbox (React)"}El Sandbox no es un sitio cerrado: se publica como el paquete React `postext-sandbox`, de modo que cualquier plataforma editorial, portal educativo o CMS puede incrustar el editor completo con sus propios estilos, idiomas y presets sin depender de servidores externos.
:::

## Cuatro salidas digitales desde un único árbol (VDT)

El gran quebradero de cabeza de la edición multicanal consiste en mantener sincronizadas la versión impresa, la versión web y el libro electrónico. En Postext ese problema desaparece porque todos los renderizadores leen el mismo Árbol Virtual del Documento (VDT), como sintetiza :ref{id="output-targets"}.

### Canvas: edición instantánea en vivo

:index{term="Canvas (renderizador)"}El renderizador de **Canvas** dibuja cada página directamente sobre el lienzo del navegador usando las coordenadas reales del VDT. Admite zoom hasta el 400 %, visualización en pliegos enfrentados, superposición de la rejilla de línea base, marcas de corte y previsualización de tintas especiales. Es el mismo renderizador que alimenta las texturas nítidas de la vista 3D Folio y que genera imágenes JPEG o PNG desde scripts.

### HTML: lectura web sin fricciones

:index{term="HTML (renderizador)"}El renderizador **HTML** convierte el VDT en marcado semántico limpio —encapsulado en *Shadow DOM* cuando se incrusta en una aplicación— con dos modos de lectura: **vista fiel a la página** (reproduce las columnas y la composición original) y **lectura continua adaptable** (ideal para teléfonos, con control de tamaño de letra y tema claro u oscuro). En HTML los vídeos se reproducen directamente, los enlaces son clicables sin generar códigos QR impresos y los ejercicios permiten responder y autocorregirse en vivo.

### PDF accesible (PDF/UA) y formularios interactivos

El paquete `postext-pdf` construye el archivo **PDF** directamente a partir de las métricas reales del VDT —sin pasar jamás por la función «Imprimir a PDF» del navegador—. Eso garantiza control absoluto sobre fuentes incrustadas (con subconjuntos automáticos WOFF2/TrueType/OpenType para mantener archivos ligeros), vectores SVG nativos, enlaces internos en el índice, marcadores de navegación y precisión submilimétrica.

Además, todo PDF generado por Postext nace **accesible por defecto (PDF/UA-1)**:index{term="PDF!accesible (PDF/UA)"} incluye un árbol completo de etiquetas estructurales (`H1`–`H6`, `P`, `L`, `Table`, `Figure`), orden de lectura real, idioma del documento, textos alternativos en imágenes y fórmulas, y marca las cabeceras repetidas y los puntos guía como artefactos para que un lector de pantalla jamás interrumpa la lectura en voz alta.

Cuando el documento es una ficha administrativa, un examen o un cuestionario, los chips interactivos con atributo `field` se convierten en **campos rellenables nativos del PDF** (texto, números, casillas de verificación, listas desplegables y campos calculados que suman o promedian automáticamente), dibujados exactamente con la tipografía y el estilo del libro.

### EPUB 3: maquetación fija y libro fluido

El paquete `postext-epub` exporta archivos **EPUB 3**:index{term="EPUB 3"} válidos y verificados en dos modalidades complementarias que compara :ref{id="epub-renditions"}:

- :index{term="EPUB 3!maquetación fija"}**Maquetación fija (*Fixed Layout*):** conserva cada página, columna, figura, pliego y rotulación de cómic tal como sale en papel. Es la opción natural para manuales ilustrados, libros de texto con páginas compuestas, revistas, álbumes infantiles y cómics (con lectura guiada viñeta a viñeta).
- :index{term="EPUB 3!libro fluido"}**Libro fluido (*Reflowable*):** recompone la estructura semántica para que el lector elija tamaño de letra, familia tipográfica, márgenes y modo nocturno en cualquier dispositivo de tinta electrónica, preservando notas emergentes, tablas, matemáticas, índice interactivo y ejercicios respondibles.

:::callout{type="try"}
En la barra superior del Sandbox, pulsa **EPUB 3** para inspeccionar esta misma guía alternando entre el modo *Maquetación fija* y *Fluido*. Después abre **Exportar** y observa que puedes descargar cualquiera de las salidas —incluido el archivo abierto `.postext`— en un único clic.
:::

## Formularios interactivos y campos calculados en el PDF

:index{term="formularios en el PDF"}En manuales técnicos, cuadernos de laboratorio, fichas administrativas o exámenes, un libro impreso a menudo necesita espacios que el lector pueda rellenar directamente en su ordenador. En Postext no hace falta abrir Acrobat a posteriori para dibujar cajetines a mano: cualquier marca `:chip` con atributo `field` se transforma en un campo AcroForm nativo del PDF.

```markdown {title="formulario.md"}
Nombre: :chip[ ]{field="nombre"}
Unidades: :chip[0]{field="uds"}
Precio: :chip[12]{field="precio"}
Total: :chip[0]{calc="uds*precio"}
```

Los campos admiten texto libre, números, casillas de verificación, selectores de opciones y fórmulas automáticas (`sum`, `avg`, `min`, `max` o expresiones aritméticas) que se recalculan solas en Acrobat, Firefox y la mayoría de visores modernos, dibujados con la misma familia tipográfica y paleta del libro.

## Accesibilidad real sin esfuerzo extra

:index{term="accesibilidad (EAA)"}Cumplir la normativa europea de accesibilidad (EAA) y el estándar **PDF/UA-1** suele costar horas de etiquetado manual tras exportar desde herramientas clásicas. En Postext la accesibilidad nace directamente del modelo semántico del documento:

- Cada nivel de título genera su etiqueta `H1`–`H6` y su entrada en el árbol de marcadores del PDF.
- Las listas, tablas con cabeceras, notas al pie, citas y figuras llevan sus etiquetas estructurales y su texto alternativo (`altText`).
- Las fórmulas matemáticas y partituras musicales incluyen descripciones legibles, mientras que las cabeceras repetidas, los folios y los puntos guía del índice se declaran como artefactos para no interrumpir la lectura en voz alta.

## Incrustar el Sandbox o el visor en tu aplicación

Si desarrollas una plataforma web —un CMS editorial, una herramienta de documentación o un portal educativo—, puedes incorporar tanto el visor ligero (`postext-viewer`) como el editor completo (`postext-sandbox`) con un único componente React:

```tsx {title="Editor.tsx"}
import { PostextSandbox }
  from 'postext-sandbox';

export function EditorLibro() {
  return (
    <PostextSandbox
      locale="es"
      initialMarkdown={capitulo}
    />
  );
}
```

El componente se ejecuta íntegramente en el navegador del usuario, respeta el idioma elegido y permite inyectar tus propios presets corporativos, colecciones de fuentes y manejadores de guardado en tu servidor.

## Compartir borradores y generar imágenes por script

Además de incrustar el Sandbox completo, el ecosistema incluye herramientas ligeras para flujos web cotidianos:

- **Enlaces permanentes y proyectos compartidos:** el Sandbox puede abrir directamente un preset en una edición concreta mediante parámetros de URL (`#preset=mi-libro&lang=es`), facilitando que un editor envíe una prueba revisable por correo en un solo enlace.
- **Imágenes de página desde scripts:** cualquier entorno con Node, Bun o Deno puede renderizar portadas, miniaturas de catálogo o pliegos de muestra en JPEG o PNG a la resolución que necesites mediante `postext images` o llamando a `renderPage()` sobre un canvas en servidor.

:::callout{type="concept" title="Misma geometría en pantalla, servidor y taller"}
Tanto el visor web como el script de servidor y el exportador de imprenta consumen exactamente el mismo VDT: una portada generada en tu servidor coincide al píxel con la página 1 del PDF final.
:::

## Validación previa antes de publicar en tiendas

Los archivos de `postext epub` incluyen manifiesto OPF 3.0, navegación XHTML, metadatos de accesibilidad y fuentes incrustadas válidas para superar **EPUBCheck** a la primera en tiendas digitales y bibliotecas. Antes de entregar la edición final, conviene abrir el EPUB generado en al menos dos lectores distintos (tableta y tinta electrónica) y comprobar en el panel **Revisión** que todas las figuras llevan texto alternativo y buen contraste.

Con las salidas digitales resueltas desde un único cálculo, el capítulo siguiente aborda el salto al papel físico: preimpresión PDF/X, tintas metálicas, troqueles, cubiertas con lomo automático y simulación fotorrealista en Folio 3D.
