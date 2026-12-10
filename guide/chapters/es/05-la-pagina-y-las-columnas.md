# La página, la rejilla y las columnas {#columns lead="Si la línea es el pulso de un libro, la página es su arquitectura. Márgenes generosos, una medida cómoda, una rejilla de línea base compartida y columnas que terminan a la par transforman un documento corriente en una obra con presencia." summary="Geometría del pliego, medida e interlineado, columnas, rejilla y equilibrio"}

Antes incluso de leer la primera palabra, el lector percibe la proporción de una página abierta. Un margen interior demasiado estrecho obliga a forzar el lomo para leer las líneas cercanas al centro; un margen exterior pobre deja los pulgares tapando el texto; unas columnas descompensadas transmiten sensación de borrador. En Postext, toda esa arquitectura se declara una sola vez con medidas físicas exactas.

:index{term="medianil (gutter)"}:index{term="sangrado (bleed)"}La :ref{id="page-geometry-spread"} reúne en un mismo plano todos los elementos geométricos de un pliego enfrentado: la línea de **corte** (*trim*), el **sangrado** de 3 milímetros que garantiza que las bandas de color lleguen sin hilos blancos hasta el borde guillotinado, los **márgenes en espejo**, las **cabeceras vivas**, el **medianil** entre columnas y la **rejilla de línea base** que amarra todo el conjunto con precisión milimétrica en todo el pliego abierto sin perder la proporción.

## Geometría de la página y formatos habituales

:index{term="márgenes en espejo"}Un libro en Postext puede usar cualquiera de los tamaños estándar de la industria editorial —recogidos en :ref{id="preset-sizes"}— o dimensiones personalizadas en milímetros, pulgadas o puntos. Al activar `margins.mirror: true`, los márgenes izquierdo y derecho se interpretan como **interior (lomo)** y **exterior (corte)** y se intercambian automáticamente entre página par (verso) e impar (recto).

:index{term="formatos de página"}Los folios también obedecen la lógica del libro: puedes usar números arábigos, romanos en minúscula (`i, ii, iii`) para los preliminares o reiniciar la numeración cuando empieza el capítulo 1, mientras el visor siempre distingue el número impreso en la página de su posición física dentro del pliego. Esa separación entre folio lógico y hoja física evita errores al preparar pliegos de cubierta, índices analíticos o cuadernillos especiales.

## Medida, cuerpo e interlineado: el triángulo clave

:index{term="medida e interlineado"}En tipografía hay tres números inseparables: el **cuerpo** de la letra, el **interlineado** (distancia entre dos líneas base consecutivas) y la **medida** (ancho útil de la columna). Si aumentas la medida, el ojo necesita más interlineado para encontrar sin perderse el principio de la línea siguiente.

Esta misma guía usa una página de 210 × 280 milímetros con márgenes de 20 milímetros a cada lado, lo que deja una caja de texto de 170 milímetros. Compuesta a una sola columna, cada línea superaría los 115 caracteres y resultaría agotadora. Al dividirla en dos columnas con un medianil de 7,5 milímetros, cada columna mide 81,25 milímetros y alberga entre 50 y 62 caracteres por línea en Lora de 9,5 puntos sobre 15,6 puntos de interlineado: justo en el centro de la zona de máxima comodidad lectora.

:::callout{type="concept" title="La regla práctica de la medida"}
Apunta siempre a **45–75 caracteres por línea** (incluidos espacios) y a un interlineado entre **1,35 y 1,5 veces el cuerpo**. Si tu formato es ancho (A4, revista o 21 × 28 cm), pasa a dos columnas o a columna y media en lugar de estirar las líneas de borde a borde.
:::

## Tres estructuras de columna para cada género

Postext ofrece tres configuraciones de columna listas para adaptarse a cualquier género editorial, mostradas en :ref{id="column-structures"}:

1. **Una columna (`single`):** ideal para novelas, ensayos, biografías y formatos de bolsillo o 15 × 23 cm, donde la lectura lineal agradece un bloque limpio y sosegado.
2. **Dos columnas (`double`):** el estándar de revistas, manuales técnicos, catálogos y guías ilustradas de formato grande; permite combinar ritmo ágil con tablas, figuras y recuadros de una o dos columnas.
3. :index{term="columna y media"}**Columna y media (`one-and-a-half`):** una columna principal amplia junto al lomo y una columna lateral estrecha en el margen exterior reservada para figuras, definiciones, notas o iconos. Es el formato predilecto de los libros de texto modernos y manuales científicos.

Entre columnas puedes configurar el ancho del medianil (`gutterWidth`) y, si el estilo lo pide, trazar un filete vertical divisorio que se interrumpe limpiamente ante bandas, figuras o títulos de página completa.

## Títulos con jerarquía y sin cortes desafortunados

Los títulos de niveles `#` a `######` articulan la lectura y estructuran el índice. En Postext, cada nivel define su fuente, tamaño, peso, color, plantilla de numeración (`{1}.{2}` para numeración decimal o vacía si prefieres títulos limpios como los de esta guía) y si debe abrir página nueva respetando paridad par o impar.

:index{term="capitulares (dropCap)"}Por defecto, `headings.keepWithNext: true` garantiza que un epígrafe jamás quede huérfano al pie de una columna sin al menos dos líneas del párrafo que introduce. Además, un nivel 1 puede llevar **letra capitular automática** (`dropCap`) sobre su primer párrafo —exactamente como la inicial en Fraunces y las tres palabras en versalitas que abren cada capítulo de este manual— y un diseño completo de apertura con banda a sangre.

## La rejilla de línea base: armonía invisible

Si abres un buen libro a contraluz, observarás que las líneas del anverso coinciden exactamente con las del reverso, y que en una doble página las líneas de la columna izquierda y derecha están perfectamente niveladas. Ese efecto se logra gracias a la **rejilla de línea base**:index{term="rejilla de línea base"}.

En Postext, el ritmo vertical nace del interlineado del cuerpo (15,6 puntos en esta guía). Cuando un elemento de altura distinta —un título en Bricolage Grotesque, un recuadro, una lista o una fórmula matemática— interrumpe ese pulso, el motor ajusta el espacio posterior en la fracción exacta necesaria para que la siguiente línea de texto corrido vuelva a encajar en la rejilla, como muestra :ref{id="baseline-and-balance"}.

## Columnas que terminan a la par

Nada delata antes una maquetación automática mediocre que una página donde la columna izquierda llega hasta el margen inferior y la derecha se queda tres líneas más corta. Para evitarlo, Postext aplica un **equilibrado de columnas en tres niveles de prioridad**:index{term="equilibrado de columnas"}:

1. **Aire sobre los títulos:** añade o absorbe hasta una línea de rejilla por encima de los epígrafes internos antes de tocar el texto.
2. **Espacio entre bloques:** reparte discretamente pequeños incrementos de aire antes y después de listas, recuadros o citas.
3. **Ajuste de densidad de párrafo:** como último recurso en una página sin títulos ni recuadros, pide al cortador Knuth–Plass que componga un párrafo una línea más largo o más corto sin romper la legibilidad.

Al final de un capítulo ocurre el ajuste complementario: en lugar de llenar la columna izquierda hasta abajo y dejar la derecha casi vacía, el motor reparte equitativamente las líneas restantes entre ambas columnas para que el capítulo cierre con elegancia y simetría.

## Bandas de página completa y control del equilibrio

:index{term="bandas de página completa"}Un título de nivel 1, una figura panorámica, una tabla ancha o un recuadro oscuro con cifras clave pueden abarcar todo el ancho de la caja (`span: "page"`). Cuando una banda cruza la página a mitad de altura, Postext equilibra las columnas que quedan *por encima* de la banda antes de continuarla por debajo, de modo que la lectura siga siempre un orden claro de izquierda a derecha sin confusión visual.

Si en algún proyecto buscas un control estricto de las reglas de maquetación —por ejemplo, prohibir que una lista se parta entre dos columnas o impedir que una figura viaje dos páginas más lejos—, puedes configurar cada regla en modo `allow`, `warn` (avisa en el panel Revisión) o `avoid` (el motor busca una alternativa válida automáticamente).

:::callout{type="try"}
Abre el panel **Diseño › Página y columnas** y cambia temporalmente el diseño de *Dos columnas* a *Una columna* o activa la superposición visual de la rejilla en la barra superior del Canvas. Comprobarás cómo cada línea del cuerpo, incluso después de epígrafes y recuadros, cae clavada sobre las líneas guía.
:::

## Cuatro recetas probadas de geometría editorial

Si empiezas un libro nuevo y dudas sobre qué tamaño de página, márgenes y columnas elegir, estas cuatro combinaciones clásicas ofrecen un punto de partida sólido y probado en imprenta:

- **Novela o ensayo literario (150 × 230 mm):** una columna sosegada, márgenes en espejo de 22 mm interior y 18 mm exterior, cuerpo serif de 10,5 pt sobre 15 pt y sangría de 4,5 mm.
- **Manual técnico o guía visual (210 × 280 mm):** dos columnas con medianil de 7,5 mm, márgenes de 20 mm a los lados y cuerpo de 9,5 pt sobre 15,6 pt de interlineado, como esta guía.
- **Libro de texto o manual científico (190 × 260 mm):** *columna y media*, con caja principal de 110 mm junto al lomo y lateral de 42 mm en el exterior para definiciones, iconos y figuras.
- **Informe ejecutivo o memoria (A4, 210 × 297 mm):** una columna amplia con márgenes de 28 mm o dos columnas con medianil de 9 mm cuando predominan tablas comparativas, indicadores visuales, anexos estadísticos y series de datos técnicos.

## Paridad de páginas y remates limpios

:index{term="paridad de páginas"}En un libro impreso las páginas viajan enfrentadas: **verso** (par, izquierda) y **recto** (impar, derecha). Cada título controla su regla `breakBefore.parity`:

- **`any`:** abre en la página siguiente sin hojas de cortesía; útil en informes digitales.
- **`odd` o `even`:** fija el lado de apertura sin intercalar hoja en blanco si la siguiente página ya coincide.
- **`always-odd`:** abre cada parte y capítulo en página impar dejando siempre una página en blanco a la izquierda —la regla clásica de esta guía—.

:::callout{type="concept" title="Diseñar por pliegos"}
Un lector casi nunca ve una página aislada: contempla dos páginas a la vez. Activa la vista de pliegos enfrentados en el Canvas y revisa siempre el peso visual conjunto de cada doble página.
:::

## Expresar la geometría en la configuración

Declarar esta arquitectura en `config.page` requiere unas pocas líneas en milímetros reales:

```json {title="geometria.json"}
"page": {
  "width":  { "value": 210, "unit": "mm" },
  "height": { "value": 280, "unit": "mm" },
  "margins": { "mirror": true }
}
```

Combina esta base con `layout` y el equilibrado automático para probarla en **Folio 3D**.
