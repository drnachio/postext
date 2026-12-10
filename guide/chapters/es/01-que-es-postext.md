:::part{number="I" title="Fundamentos" palette="band=#2b4acb"}
1. Qué es Postext y por qué existe
2. Cómo piensa el motor
3. Escribir en Markdown editorial
:::

# Qué es Postext y por qué existe {#por-que lead="Durante cinco siglos la imprenta perfeccionó el arte de componer páginas legibles; la web, en cambio, nació para mostrar interfaces flexibles. Postext tiende el puente entre ambos mundos: convierte texto en Markdown en libros, revistas y manuales con rigor editorial." summary="La diferencia entre diseñar una web y componer un libro, y cómo Postext la resuelve"}

Postext es un **motor de maquetación editorial de código abierto** que lleva el oficio clásico de la tipografía al navegador y a la línea de comandos. Su premisa es directa y liberadora: tú escribes el contenido en Markdown enriquecido:index{term="Markdown enriquecido"}, defines el aspecto visual mediante un objeto de configuración:index{term="configuración"} y el motor calcula la geometría exacta de cada página en unidades reales —milímetros y puntos tipográficos—.

A partir de ese único cálculo, Postext genera cuatro salidas coherentes entre sí: una vista previa interactiva en canvas, una edición en HTML para lectura web, un PDF listo para imprenta y un libro electrónico EPUB 3. Lo que ves mientras editas en pantalla coincide línea por línea, salto por salto y margen por margen con lo que recibirá la imprenta.

Este mismo manual es la mejor demostración. Nadie ha arrastrado manualmente una figura a una esquina ni ha tecleado los números de página del índice. Las portadillas en cinco colores, las capitulares que abren cada capítulo, las cabeceras vivas, los diagramas vectoriales, la tira de cómic, la partitura y los ejercicios interactivos salen de un solo archivo abierto `.postext`.

:::callout{type="try" placement="top"}
Abre el panel **Texto** del Sandbox, selecciona este primer capítulo y añade o borra una frase en este párrafo. Observa cómo la página se recompone en milisegundos, las columnas vuelven a igualarse al pie y todos los números del índice se actualizan sin que tengas que tocar nada.
:::

Si prefieres una vista rápida antes de entrar en materia, :ref{id="postext-showreel"} resume en dos minutos cómo trabaja el motor y qué produce. En la vista Folio 3D el vídeo se reproduce sobre el propio papel; en la versión impresa, basta escanear el código QR.

Todo lo que verás a lo largo de estas páginas —desde una novela sencilla hasta manuales técnicos, revistas, cómics o cursos interactivos— responde siempre a esa misma disciplina: texto limpio por un lado, reglas tipográficas declarativas por el otro.

## Dos oficios distintos: diseñar interfaces y componer páginas

:index{term="CSS y maquetación editorial"}El CSS moderno es extraordinario para construir aplicaciones web. Flexbox, Grid y las consultas de contenedor permiten crear paneles, formularios y diseños que se adaptan con fluidez a cualquier pantalla. Sin embargo, diseñar una aplicación y componer un libro son problemas de distinta naturaleza, como resume visualmente :ref{id="web-vs-editorial"}.

En una interfaz web, la ventana manda: el lector desplaza el contenido sin principio ni final fijos y cada componente responde de forma local a su contenedor. En una publicación editorial, en cambio, **la página tiene límites físicos**. Cada hoja posee un formato cerrado, unos márgenes que respetan el lomo y el corte, y una secuencia de columnas donde texto, imágenes y notas deben convivir sin atropellarse.

:::callout{type="concept" title="La regla de oro de la maquetación editorial"}
En un libro, ninguna decisión es local. Mover una figura tres líneas hacia abajo altera el equilibrio de la columna, desplaza una nota al pie, cambia el salto de página y actualiza el índice analítico veinte hojas más atrás.
:::

Cuando intentamos maquetar libros, manuales o informes extensos únicamente con CSS, nos topamos con carencias estructurales que :ref{id="feature-comparison"} sintetiza punto por punto:

1. **Columnas equilibradas que conocen su contenido.** El reparto en columnas de CSS distribuye líneas sin entender si hay un título huérfano, una figura flotante esperando hueco o un margen superior que podría absorberse para que ambas columnas terminen a la par.
2. **Corte de líneas por párrafo entero.** El navegador corta cada línea de forma voraz: llena la primera y pasa a la siguiente sin mirar atrás. Un tipógrafo profesional evalúa el párrafo completo para repartir el espacio de manera homogénea y evitar ríos blancos.
3. **Control real de huérfanas, viudas y líneas cortas.** Dejar la primera o la última línea de un párrafo aislada en un salto de columna rompe la lectura, y dejar una palabra diminuta sola en la última línea (una *línea corta* o *runt*) afea el cierre del párrafo.
4. **Rejilla de línea base compartida.** En cualquier publicación bien editada, las líneas de la columna izquierda y la derecha descansan exactamente a la misma altura, de modo que las páginas se miran en armonía a través del medianil y del papel.
5. **Aparato editorial completo.** Cabeceras vivas que cambian en cada capítulo, folios en numeración romana o arábiga, capítulos que abren siempre en página par o impar, notas ancladas a la columna que las cita e índices automáticos con folios exactos. Así, incluso cuando añades un capítulo entero al comienzo del libro, toda la estructura de folios, cabeceras e índices se reajusta al instante sin perder coherencia ni obligarte a repaginar a mano.

:::callout{type="quote" placement="top"}
_La maquetación editorial es un problema de equilibrio global. Al navegador se le dio un lenguaje excelente para describir cajas, pero nunca el motor para equilibrar un libro entero._
:::

## Qué problema resuelve frente a las herramientas clásicas

:index{term="InDesign (.idml)"}Es natural preguntarse por qué no usar simplemente un procesador de texto, Adobe InDesign o LaTeX. Cada una de esas herramientas cumple muy bien su función, pero nació en una época distinta y bajo supuestos ajenos a la web moderna, como compara :ref{id="tools-comparison"}.

- **Los procesadores de texto** permiten redactar con facilidad, pero su control tipográfico es limitado y cualquier cambio de extensión en un capítulo descoloca figuras, tablas y saltos de página sin criterio estable.
- **Adobe InDesign** sigue siendo el estándar de los estudios de autoedición, pero exige trabajo manual página a página, depende de archivos propietarios de escritorio y no puede incrustarse en una aplicación web ni automatizarse con facilidad desde un flujo de código.
- **LaTeX** ofrece una composición matemática y académica admirable, pero su sintaxis resulta árida para autores no técnicos, su entorno de compilación vive fuera del navegador y sus plantillas visuales son difíciles de personalizar y compartir en equipo.

Postext combina lo mejor de ambos mundos: incorpora las reglas editoriales que hicieron grandes a TeX y a la autoedición profesional, pero lo hace como una **biblioteca ligera en JavaScript y WebAssembly** que funciona en el navegador, en Node, en Bun o desde un único ejecutable de línea de comandos.

## Cinco siglos de oficio dentro de un motor moderno

Las normas que aplica Postext no son caprichos técnicos: recogen siglos de experiencia lectora. Sabemos que el ojo humano lee con mayor comodidad líneas de entre 45 y 75 caracteres —por eso este manual usa dos columnas en lugar de líneas que cruzan los 170 milímetros de la página—. Sabemos también que el texto justificado exige una textura gris uniforme, sin grietas verticales, y que una ilustración debe aparecer siempre *después* de la frase que la menciona, nunca antes.

Durante generaciones, los cajistas aplicaban estas reglas a mano en el taller. En 1978, Donald Knuth trasladó el corte óptimo de párrafos al software con TeX. Postext recoge ese testigo y extiende esa automatización al libro completo: desde las citas y las tablas partidas entre páginas hasta los cómics, las partituras musicales, los ejercicios educativos y la preimpresión profesional en PDF/X.

## Cómo aprovechar esta guía y para quién está escrita

Esta guía se organiza en **cinco partes progresivas** para que puedas aprender a tu ritmo:

- **Parte I · Fundamentos** explica por qué existe Postext, cómo funciona su tubería interna y cómo escribir contenido con su Markdown enriquecido. Al terminar el capítulo 3 ya sabrás redactar documentos completos.
- **Parte II · El oficio tipográfico** recorre la composición de lo pequeño a lo grande: línea y párrafo, rejilla y columnas, figuras y recuadros, y arquitectura de libros multilingües.
- **Parte III · Más allá del texto corrido** muestra con ejemplos vivos las páginas compuestas por plantillas, los cómics rotulados por el motor, las partituras musicales y los ejercicios corregibles.
- **Parte IV · De la pantalla a la imprenta** cubre el Sandbox interactivo, las salidas digitales, la preimpresión profesional, la vista 3D Folio y la automatización con CLI, Word, InDesign y agentes de IA.
- **Parte V · Integración y desarrollo** guía a equipos de ingeniería para incrustar `postext-viewer`, consultar geometría UTF-16, conservar anclas y marcas tras revisiones, editar en la página y desplegar en Node y producción.

Si formas parte de una **editorial**, podrás mantener un único original para imprenta, web y EPUB. Si creas **cursos o documentación técnica**, dispondrás de fórmulas, código, tablas y ejercicios sin pelearte con la paginación. Si eres **desarrollador**, integrarás composición profesional con unas pocas líneas de código. Y si eres **diseñador**, describirás el estilo una sola vez y lo verás cumplirse con fidelidad en cientos de páginas.

:::callout{type="note" title="Qué no pretende ser Postext"}
Postext no sustituye a CSS para construir interfaces ni pretende ser un lienzo de dibujo libre donde arrastras cada caja a mano. Su fuerza radica en separar con claridad el **contenido** (que vive en el Markdown) de la **forma** (que vive en la configuración), para que cualquier cambio se propague sin esfuerzo por todo el libro.
:::

## Qué necesitas para empezar hoy mismo

No hace falta instalar ningún programa pesado ni configurar un entorno de compilación para crear tu primer libro. Tienes dos entradas inmediatas según cómo prefieras trabajar:

- **En el navegador:** abre **postext.dev**, entra en el Sandbox y empieza a editar esta misma guía o crea un libro en blanco desde el panel **Libros**. Todo se guarda localmente en tu equipo y puedes exportar PDF, EPUB o `.postext` sin registrarte.
- **Desde tu terminal:** instala el ejecutable único `postext` (o usa `npx postext-cli`) para compilar carpetas de capítulos Markdown en menos de un segundo, vigilar cambios en vivo con `--watch` o integrar la generación de libros en tu repositorio de Git.

Además, cualquier proyecto empezado en el navegador se descarga como archivo abierto `.postext`, se versiona en Git en tu editor favorito y vuelve al Sandbox cuando necesites afinar el diseño.

## Qué habrás dominado al terminar este libro

Al cerrar la última página sabrás redactar manuscritos limpios en Markdown enriquecido, elegir una geometría de página equilibrada, controlar flotantes, tablas, páginas compuestas, cómics y ejercicios, y preparar archivos listos tanto para lectura digital (HTML y EPUB 3) como para imprenta profesional en PDF/X.

Si además integras Postext dentro de una aplicación web o un servidor, dominarás el visor interactivo, la traducción entre rangos UTF-16 y píxeles, las anclas resistentes a revisiones, la edición directa en página y los requisitos de rendimiento y seguridad.

En el capítulo siguiente abrimos el capó del motor para ver paso a paso cómo transforma texto plano y configuración declarativa en un árbol geométrico determinista que alimenta con idéntica precisión la pantalla, la web y la imprenta.
