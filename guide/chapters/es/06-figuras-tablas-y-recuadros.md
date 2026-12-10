# Figuras, tablas, recuadros y notas {#boxes lead="Un libro vivo no es solo un río de párrafos. Alrededor del texto principal conviven diagramas vectoriales, tablas que cruzan páginas, recuadros con identidad propia, marcas en línea, notas al pie y un índice analítico que recuerda cada término." summary="Flotantes, zonas seguras, tablas, vectores SVG, recuadros, chips, notas e índice"}

Todo aquello que acompaña al texto corrido sin ser un párrafo más —ilustraciones, fotografías, gráficos SVG, tablas de datos y vídeos— recibe en Postext el nombre de **recurso**. Separar los recursos del texto en Markdown tiene una ventaja inmediata: puedes definir una sola vez su imagen, su texto alternativo, su pie y su estilo de colocación, y dejar que el motor los numere y los sitúe en el mejor hueco disponible.

## Cómo flotan las figuras (sin perder nunca el hilo)

:index{term="flotantes"}Cuando citas una ilustración mediante `:ref{id="…"}` —como hacemos aquí con :ref{id="float-placement-safezone"}—, el motor imprime automáticamente la etiqueta numerada (*Figura 6.1*) y busca el primer hueco válido **después** de esa mención, siguiendo el orden estricto que ilustra la propia figura: primero el pie de la misma columna, después la cabeza y el pie de la columna siguiente y, para piezas anchas (`span: "page"`), la cabeza o el pie de la página siguiente.

Cuatro principios garantizan que un flotante jamás confunda al lector:

- **Nunca aparece antes de su cita** ni se encoge de forma desproporcionada para entrar a la fuerza en un hueco minúsculo.
- **Mantiene su orden dentro de cada secuencia:** la Figura 6.2 nunca saldrá antes que la Figura 6.1, pero una tabla esperando sitio no bloquea el paso a las figuras.
- **No escapa de su capítulo:** las aperturas de capítulo y las portadillas de parte actúan como barreras firmes.
- **Se alinea con la rejilla de línea base:** tanto las bandas superiores como los pies de figuras inferiores descansan en registro con el texto vecino.

:index{term="ajuste de contorno"}:index{term="zona segura (safeArea)"}:index{term="láminas (plate)"}Los campos de colocación disponibles se resumen en :ref{id="placement-options"}. Además de flotar, una fotografía puede declararse como **lámina** (`plate: true` o `plate: "bleed"` para llenar la página a sangre sin cabeceras ni folios), puede hacer que el texto rodee su caja o incluso su silueta recortada (`wrap: "contour"`), y puede definir una **zona segura** (`safeArea`): un rectángulo protegido que permite al motor recortar unos milímetros de cielo o borde para equilibrar una columna sin dañar nunca el motivo principal.

## Vectores nítidos, tablas partidas y vídeos con QR

:index{term="figuras vectoriales SVG"}Los diagramas **SVG** se dibujan como vectores nativos en Canvas, HTML y PDF: curvas de Bézier, líneas finísimas, transparencias y trazados de recorte conservan nitidez infinita al ampliar el PDF, como comprueban :ref{id="vector-rosette"}, :ref{id="vector-chart"} y :ref{id="vector-clip"}. Mejor aún: el texto dentro de un SVG sigue siendo texto real con fuentes incrustadas, seleccionable y buscable en el PDF, y traducible en cada idioma del libro sin reabrir un programa de ilustración. Para imprimir a una sola tinta, un ajuste recolorea todos los diagramas en tonos de un único color según su luminancia.

:index{term="tablas!cabecera repetida"}:index{term="tablas partidas"}Las **tablas** funcionan como recursos estructurados con cabeceras repetibles, celdas combinadas, alineaciones y estilos globales. Si una tabla supera la altura de la página, Postext la divide automáticamente entre páginas repitiendo sus filas de cabecera, añadiendo *(cont.)* al pie, cerrando cada tramo con un aviso de *Continúa* y evitando cortar jamás por en medio de celdas fusionadas.

:index{term="vídeos con QR"}Los **vídeos** se comportan como un recurso más con numeración propia (*Vídeo 1.1*). En la vista HTML, en EPUB y sobre la propia página 3D de Folio se reproducen directamente; al imprimir en PDF, Postext compone el fotograma de portada con un icono de reproducción y un código QR que abre el vídeo desde el papel.

## Recuadros, anidamiento y marcas en la línea

Para destacar definiciones, avisos, ejercicios o apartes visuales, Postext ofrece `:::callout{type="…"}`:index{term="recuadros"}. La configuración define estilos reutilizables —esta guía emplea *Pruébalo*, *Idea clave*, *En el Markdown*, *Nota técnica*, *Cita destacada*, *Aparte* y *En cifras*— controlando su fondo, filete, franja lateral o superior, esquinas, tipografía y si permanecen en el flujo o flotan al pie de columna.

:index{term="recuadros!anidados"}Un recuadro puede incluso **anidarse dentro de otro** para combinar contextos —por ejemplo, una instrucción práctica dentro de una nota técnica— o llevar columnas equilibradas en su interior con `:::columns`:

:::callout{type="note" title="Dos recuadros en un mismo bloque"}
Este recuadro exterior es una *Nota técnica* con `keepTogether: true`, por lo que viaja junto al recuadro interior como una unidad indivisible.

:::callout{type="try"}
En el panel **Texto**, localiza este bloque y borra la línea `:::` que cierra el recuadro interior. El panel **Revisión** te señalará al instante el bloque sin cerrar.
:::

Tras el recuadro interior, el exterior retoma su estilo original sin perder coherencia.
:::

Cuando un comentario no necesita interrumpir la lectura principal, basta añadir `placement="bottom"` o `"top"` para que flote como una figura hasta el borde de la columna, exactamente como el recuadro con filete dorado que ves al pie.

:index{term="recuadros!flotantes"}:::callout{type="aside" placement="bottom" title="Recuadro flotante con marcador"}
Este estilo *Aparte* sustituye el fondo sólido por una columna estrecha con un punto y un filete dorado vertical (`marker`), y flota al pie de la columna sin cortar la frase que lo precede.
:::

:index{term="chips y muestras (:chip)"}Dentro de una misma línea de texto también dispones de microcomponentes editoriales: `:chip[Esc]` dibuja una tecla :chip[Esc], `:chip[activo]{style="state"}` muestra un estado :chip[activo]{style="state"}, `:mark[palabra clave]` aplica un :mark[resaltado sutil] y `:swatch{color="#1f7a6d"}` inserta una muestra de color :swatch{color="#1f7a6d"} en plena oración.

## Notas al pie e índice analítico automático

Las **notas al pie**:index{term="notas al pie"} se escriben con `[^id]` justo tras la palabra anotada[^nota-ejemplo] y se definen en cualquier parte del capítulo como `[^id]: texto`. Postext las numera automáticamente en orden de lectura —por capítulo, en todo el libro o reiniciando en cada página—, las sitúa bajo un filete corto al pie de la misma columna donde nace la llamada y garantiza que llamada y nota nunca se separen en páginas distintas.[^nota-equilibrio] Si prefieres reunirlas al final del capítulo, basta cambiar `footnotes.placement` a `'chapterEnd'`.

[^nota-ejemplo]: Esta es una nota real al pie de columna, definida más abajo en el Markdown y numerada automáticamente por el motor.

[^nota-equilibrio]: Al equilibrar columnas, Postext descuenta la altura exacta de las notas al pie para que la página siga terminando a la par.

Por último, el **índice analítico**:index{term="índice analítico"} se alimenta de marcas escritas justo donde explicas cada término: `:index[término]` imprime la palabra y la registra, mientras que `:index{term="PDF!accesible"}` crea una subentrada silenciosa sin alterar la frase. Al final del libro, la directiva `:::index` ordena todas las entradas según el alfabeto del idioma —en español, con la *Ñ* en su propia letra—, agrupa intervalos de páginas consecutivas y convierte cada folio en un enlace clicable en el PDF.

## Tablas avanzadas y estilos de recurso propios

Las tablas de Postext admiten mucho más que filas de texto sencillo. Cada celda puede contener Markdown en línea, párrafos múltiples, listas cortas, color de fondo propio —por ejemplo, para destacar totales o códigos de color— e incluso una pequeña imagen o icono. El estilo global `tableStyle` controla tipografías, relleno de cabecera, separación interna y el trazado de filetes (`grid`, `horizontal`, `outer` o `none`), y el editor del Sandbox permite transponer filas y columnas con un solo clic.

Además de las secuencias predefinidas (*Figura*, *Tabla* y *Vídeo*), puedes declarar tantos **tipos de recurso propios**:index{term="recursos!tipos propios"} como necesite tu obra —*Mapa*, *Lámina*, *Gráfico*, *Documento* o *Ejemplo*—. Cada tipo define su nombre singular y plural, su prefijo abreviado para las citas (`Map.`), su plantilla de numeración (`{h1}.{n}` o correlativa en todo el libro), su estilo de pie y su colocación predeterminada.

## Recuadros con diseño propio y referencias cruzadas

:index{term="recuadros!con diseño propio"}Cuando un recuadro necesita colocar elementos con precisión gráfica —por ejemplo, una ficha de personaje, una tarjeta con dos valores enfrentados o un rótulo sobre un trazado—, el estilo de recuadro puede llevar su propio **diseño (`design` + `setsContent: true`)**. En ese diseño, los marcadores `{boxText}`, `{boxText.1}` y `{boxText.2}` leen cada párrafo del bloque `:::callout` y lo dibujan en su posición exacta sin mover una sola palabra del Markdown a la configuración.

Para guiar al lector dentro de obras extensas, combina las marcas de índice con atributos avanzados: `main` destaca en negrita la página donde se define un concepto, `range="start"` y `range="end"` marcan un pasaje que abarca varias páginas (por ejemplo, *28–31*), y `see` o `seealso` generan automáticamente remisiones (*véase también…*). Así el índice analítico crece de forma orgánica al ritmo del manuscrito.

:::callout{type="concept" title="Una sola fuente para notas, pies e índice"}
Nada se desincroniza al reescribir un capítulo: si mueves una sección del capítulo 6 al capítulo 3, Postext renumera las figuras, traslada sus notas al pie y recalcula cada entrada del índice analítico en la misma pasada.
:::

## Pies, créditos, texto alternativo y másteres PDF

El pie de una figura o tabla es mucho más que una línea suelta debajo del recuadro. En Postext, `captionStyle` define la distancia exacta respecto al recurso, el estilo del prefijo (*Figura 6.1* en negrita y en color de parte) y el formato de la línea de **nota o crédito** (`note`), pensada para indicar la fuente de datos, la autoría de una fotografía o la licencia Creative Commons en un cuerpo menor y tono neutro.

:index{term="máster PDF (pdfFile)"}Si ya cuentas con un diagrama complejo en Adobe Illustrator o un plano técnico en PDF vectorial con tintas CMYK o fuentes especiales, puedes adjuntarlo al recurso como **máster de impresión (`pdfFile`)**: en la vista previa web se muestra su versión ligera en SVG o PNG, pero al generar el PDF final Postext incrusta directamente el máster vectorial original sin pérdida alguna.

## Buenas prácticas para imágenes y recuadros en producción

Para que tus capítulos ilustrados se mantengan ligeros, accesibles y equilibrados:

- **Elige el ancho con intención:** reserva `span: "page"` para diagramas panorámicos y tablas con muchas columnas, y usa `span: "column"` para gráficos compactos o comparativas breves.
- **Declara `width` y `height` en mapas de bits:** conocer la proporción exacta desde el manifiesto permite reservar el hueco sin saltos antes de decodificar la imagen.
- **No sobrecargues los recuadros:** un buen recuadro destaca una idea en cuatro a ocho líneas; si crece más de media columna, valora activar `keepTogether: false` para permitir que se parta limpiamente entre columnas dejando al menos dos líneas a cada lado.

:::callout{type="try"}
Pulsa sobre el pie de cualquiera de los tres diagramas vectoriales de este capítulo en el Canvas del Sandbox, cambia su colocación en el panel **Recursos** de `auto` a `top` y observa cómo la página se reequilibra al momento.
:::

Con figuras, tablas, recuadros, notas e índice trabajando coordinados desde una sola fuente, el siguiente paso consiste en escalar estas reglas a libros completos divididos en partes y publicados en varios idiomas y escrituras.
