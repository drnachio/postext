:::part{number="II" title="El oficio tipográfico" palette="band=#8f6408"}
4. El arte de la línea y el párrafo
5. La página, la rejilla y las columnas
6. Figuras, tablas, recuadros y notas
7. Arquitectura del libro y ediciones multilingües
:::

# El arte de la línea y el párrafo {#tipografia lead="Un párrafo de calidad editorial nunca se corta línea por línea. Postext evalúa el bloque entero a la vez, pondera el ritmo del espaciado, los guiones y las palabras sueltas, y escoge la combinación que ofrece la textura más serena para el ojo." summary="Algoritmo Knuth–Plass, guionado, escrituras del mundo, viudas, listas y matemáticas"}

:index{term="gris tipográfico"}La diferencia entre una página que invita a leer durante horas y otra que fatiga al tercer párrafo suele esconderse en algo que casi nadie nombra conscientemente: el **gris tipográfico**. Si entrecerras los ojos frente a un buen libro impreso, cada columna presenta una mancha gris uniforme, sin grietas blancas serpenteando hacia abajo ni líneas asfixiadas junto a otras demasiado abiertas.

Los navegadores y muchos editores de texto no consiguen esa uniformidad porque emplean un algoritmo **voraz**: llenan la primera línea con tantas palabras como quepan, ajustan los espacios de esa única línea y pasan a la siguiente sin mirar jamás atrás. Cuando toca una palabra larga al principio de la segunda línea, la primera se estira de golpe y aparece un hueco molesto.

## Cómo decide Postext dónde cortar: Knuth–Plass

Para evitar esos saltos bruscos, Postext implementa el algoritmo de **Donald Knuth y Michael Plass**:index{term="Knuth–Plass, algoritmo de"} (el mismo que hace legendaria la composición de TeX). En lugar de decidir una línea aislada, el motor modela el párrafo entero como una cadena de tres elementos básicos, ilustrados en :ref{id="knuth-plass-comparison"}:

- :index{term="cajas, gomas y penalizaciones"}**Cajas:** palabras, sílabas o fórmulas de ancho fijo que no pueden encogerse.
- **Gomas:** espacios entre palabras con un ancho natural y una elasticidad medida para estirarse o comprimirse con suavidad según la densidad de cada frase, evitando grietas blancas o líneas excesivamente apretadas.
- **Penalizaciones:** posibles puntos de corte —como una sílaba con guion— a los que se asigna un coste numérico según lo deseables que resulten.

Con ese mapa, el motor calcula cuánta deformación sufre cada línea candidata, clasifica su tensión en cuatro grados (*apretada*, *normal*, *holgada* y *muy holgada*) y suma una penalización adicional si dos guiones coinciden en líneas seguidas o si una línea muy holgada toca directamente a una muy apretada. El coste global se obtiene por programación dinámica en microsegundos y se elige el camino de menor demérito total para todo el párrafo:

$$d = (1 + b + p)^2$$

A veces, sacrificar un milímetro en la primera línea permite que las cuatro siguientes respiren con naturalidad y evita un río blanco en el centro de la columna. Esa visión de conjunto es imposible línea por línea y explica por qué un párrafo compuesto en Postext se parece inmediatamente al de un libro impreso profesional.

:::callout{type="concept" title="Justificado o en bandera: ambos se optimizan"}
Aunque solemos asociar Knuth–Plass al texto justificado, Postext también lo aplica al texto alineado a la izquierda (*en bandera*). En lugar de dejar líneas larguísimas seguidas de otras cortísimas, el motor equilibra el contorno derecho del párrafo para que la silueta resulte armoniosa y cómoda de seguir.
:::

## Separación silábica y diccionarios lingüísticos

En columnas estrechas de 75 a 85 milímetros, justificar sin dividir palabras genera huecos inevitables. Postext incluye los patrones de **separación silábica**:index{term="separación silábica"} de Liang en nueve idiomas listos para usar: español, catalán, inglés, francés, alemán, italiano, portugués, neerlandés y griego, además de soporte para ruso.

Cada idioma aplica sus propias reglas ortotipográficas: cuántos caracteres mínimos deben quedar antes y después del guion (por ejemplo, `leftmin` y `rightmin`), si las palabras en mayúsculas o las palabras cortas pueden dividirse y qué penalización tiene cada guion respecto al espaciado. Incluso puedes indicar excepciones concretas en un diccionario propio del libro —útil para marcas, topónimos o terminología médica— o marcar un pasaje breve en otro idioma con `:lang[…]{lang="en"}` para que se divida según las normas de esa lengua sin cambiar el resto del capítulo.

## Huérfanas, viudas, líneas cortas y reglas de la casa

Más allá del espaciado interno, existen pequeños defectos de final de párrafo y de salto de columna que delatan una maquetación descuidada y fatigan la vista. La :ref{id="widow-orphan-runt"} recoge los tres clásicos que Postext previene automáticamente en cada salto de columna:

- :index{term="huérfanas y viudas"}**Línea huérfana:** la primera línea de un párrafo que queda abandonada al pie de una columna mientras el resto del párrafo pasa a la siguiente.
- **Línea viuda:** la última línea de un párrafo que cae sola al comienzo de una columna nueva.
- :index{term="línea corta (runt)"}**Línea corta (*runt*):** una sola palabra breve —o un resto de menos de veinte caracteres— colgando al final de un párrafo. Cuando ocurre, el motor reevalúa el párrafo entero para ver si recogiendo ligeramente el espaciado absorbe esa palabra o si conviene bajar una compañera desde la línea anterior sin alterar el gris tipográfico.

A estos controles se suman las llamadas *reglas de la casa* de la tradición editorial: **escaleras de guiones** (evitar más de dos o tres líneas consecutivas terminadas en guion), **ríos repetidos** (palabras idénticas apiladas al principio o al final de líneas vecinas) y **espacio mínimo de última línea** (evitar líneas finales exageradamente cortas). Puedes configurar cada regla como *permitir*, *avisar en Revisión* o *evitar activamente*.

## Escrituras del mundo: chino, japonés y árabe

La tipografía profesional no termina en el alfabeto latino. Postext trata el **chino**, el **japonés** y el **árabe** como ciudadanos de primera clase, aplicando las normas nativas de cada tradición cuando cambias `config.locale`:

- :index{term="furigana (ruby)"}:index{term="chino y japonés (CJK)"}**Chino y japonés (CJK):** en estas escrituras cada ideograma ocupa un cuadrado uniforme (*em*), no hay espacios entre palabras ni separación silábica con guiones, y la puntuación sigue reglas estrictas de inicio y fin de línea (*kinsoku*), como muestra :ref{id="cjk-composition"}. La región del idioma (`zh-Hans-CN`, `zh-Hant-TW`, `ja-JP`) ajusta automáticamente la compresión de signos contiguos (como el estilo *Kaiming*), la puntuación colgante al final de línea (*burasagari*), las anotaciones *furigana* (`{kanji|lectura}`) y los signos de énfasis (*boten*). Con `writingMode: "vertical-rl"`, el libro entero gira a composición vertical de derecha a izquierda y se encuaderna por el borde derecho.
- :index{term="kashida (árabe)"}:index{term="árabe (derecha a izquierda)"}**Árabe y escrituras de derecha a izquierda:** al definir el idioma árabe (`locale: "ar"`), el motor invierte automáticamente el flujo de lectura, el orden de las columnas, los márgenes interiores y la encuadernación. Como las letras árabes se enlazan entre sí, nunca se cortan con guiones ni se espacian entre caracteres; en su lugar, el motor aplica justificación con estiramiento caligráfico (*kashida*), mantiene las vocalizaciones (*harakat*), sustituye la cursiva por negrita y respeta los bloques latinos incrustados según el algoritmo bidireccional de Unicode.

## Énfasis, cifras, listas y matemáticas vectoriales

Los detalles microtipográficos completan la calidad de una línea:

- **Familias reales y cifras:** la cursiva y la negrita usan siempre fuentes auténticas, nunca inclinaciones artificiales. Puedes elegir cifras *elzevirianas* (de caja baja, ideales para narrativa) o *tabulares* (alineadas verticalmente, imprescindibles en columnas de precios o informes).
- **Listas ordenadas y con viñetas:** admiten hasta cinco niveles con viñeta, numeración arábiga, romana o alfabética, sangría francesa alineada a la rejilla y color enlazado a la paleta del libro.
- :index{term="matemáticas (MathJax)"}**Matemáticas de calidad académica:** las fórmulas escritas en sintaxis LaTeX —como $e^{i\pi} + 1 = 0$ dentro de una frase— se componen con **MathJax como trazados vectoriales puros** en Canvas, HTML, PDF y EPUB. Las ecuaciones destacadas se asientan sobre la rejilla de línea base, soportan matrices, fracciones complejas y definiciones por casos, y conservan su texto accesible:

$$\sum_{n=1}^{\infty} \frac{1}{n^2} = \frac{\pi^2}{6} \qquad f(x) = \begin{cases} x^2 & \text{si } x \ge 0 \\ -x & \text{si } x < 0 \end{cases}$$

:::callout{type="try"}
Abre **Diseño › Tipografía** en el Sandbox y prueba a desactivar temporalmente *Corte óptimo de líneas* y *Evitar líneas cortas*. Fíjate en cómo cambian al instante el ritmo de los espacios y los cierres de párrafo en esta misma página; después vuelve a activarlos para apreciar el contraste en ambas columnas enfrentadas y notar cómo desaparecen los huecos irregulares.
:::

## Poesía, tabuladores y sangrías con criterio

No todos los textos se componen como prosa continua. Postext ofrece herramientas tipográficas específicas para géneros que requieren alineación deliberada sin recurrir jamás a filas de espacios:

- :index{term="poesía y verso"}**Verso y poesía (`:::verse`):** conserva exactamente cada salto de verso, las sangrías iniciales escritas en el original y las pausas entre estrofas. Con `keepStanzas: true` evita partir estrofas cortas (como haikus o cuartetos) entre dos páginas, y en poesía árabe clásica alinea automáticamente ambos hemistiquios separados por `||`.
- :index{term="tabuladores (:tab)"}**Tabuladores reales (`:tab`):** menús, repartos teatrales, listas de precios, baremos de examen o formularios se resuelven con paradas de tabulación en el estilo de párrafo (`tabStops`), con alineación izquierda, derecha, centrada o decimal y líneas guía de puntos o filetes finos. En el PDF etiquetado, esos puntos guía se marcan como artefactos para que un lector de pantalla lea directamente «Capítulo 4, página 20».
- :index{term="números de línea"}**Números de línea al margen (`lineNumbers`):** en ediciones críticas, obras clásicas, textos legales o antologías poéticas, el motor numera automáticamente cada cinco líneas en el margen exterior sin tener que escribir ningún número dentro del texto.

## Microtipografía: ajustes recomendados para empezar

Cuando diseñes una publicación nueva desde cero en español, estos cuatro parámetros de `bodyText` garantizan un resultado editorial sólido desde el primer borrador:

1. **Activa el corte óptimo y la división silábica en español:** activar el corte por párrafo completo (`optimalLineBreaking`) junto al guionado (`hyphenation` en `es`) elimina casi todas las líneas flojas y los ríos blancos.
2. **Elige sangría o separación, nunca ambas a la vez:** en libros y manuales, una sangría de primera línea de 4 mm (`firstLineIndent`) sin espacio extra entre párrafos mantiene la continuidad del ritmo vertical.
3. **Activa las protecciones de cierre de párrafo:** las opciones `avoidWidows`, `avoidOrphans` y `avoidRunts` trabajan coordinadas dentro del bucle de convergencia sin exigir intervención manual.
4. **Enlaza colores de énfasis a la paleta:** deja `boldColor` e `italicColor` en tinta principal (`ink`) y reserva el color de parte (`band`) para epígrafes, citas `:ref` y elementos de navegación, evitando páginas sobrecargadas.
5. **Comprueba la textura a vista de pliego:** aleja el zoom del Canvas al 50 % para observar el *gris tipográfico* global sin distraerte leyendo palabras sueltas. Un buen párrafo se reconoce de inmediato por la uniformidad de sus márgenes y la ausencia de canales verticales.

:::callout{type="concept" title="La tipografía buena no grita"}
El mejor cumplido a un ajuste tipográfico es que nadie lo note: el lector avanza página tras página sin tropiezos visuales, mientras el motor vela en silencio por cada espacio, guion y cierre de párrafo.
:::

Una vez dominada la arquitectura interna de la línea y el párrafo, el paso natural consiste en construir el recipiente que los aloja: la página, sus márgenes en espejo, la rejilla de línea base y el equilibrio entre columnas, tema del capítulo siguiente.
