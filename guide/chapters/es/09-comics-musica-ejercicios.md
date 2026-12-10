# Cómics, partituras y ejercicios interactivos {#comics lead="A primera vista, un cómic, una partitura musical y un cuaderno de ejercicios parecen ajenos a un motor de texto. Sin embargo, los tres comparten la misma esencia: un contenido estructurado en texto plano al que Postext aplica reglas precisas de rotulación, grabado y corrección." summary="Tiras y páginas de cómic, notación musical con Verovio, doce ejercicios y SCORM"}

:index{term="Verovio (partituras)"}Uno de los rasgos que distinguen a Postext de cualquier otro motor editorial es que entiende publicaciones que combinan narrativa con otros lenguajes visuales: la historieta, la música escrita y el material didáctico interactivo. En los tres casos se mantiene intacta la disciplina del motor: las ilustraciones o estilos viven en los recursos y la configuración, mientras que el guion, las notas musicales y las preguntas con sus respuestas viven en el Markdown del capítulo.

## Cómics: viñetas, bocadillos y traducción sin retoques

En la producción tradicional de cómics, traducir una obra a otro idioma obliga a borrar manualmente el texto incrustado en los dibujos y volver a rotular cada globo en un programa de diseño. Postext cambia por completo ese flujo:index{term="cómics"} partiendo de **ilustraciones limpias sin texto**.

:index{term="tiras de cómic (:::strip)"}Sobre cada dibujo se marcan una sola vez su zona segura de recorte, la posición de la boca de cada personaje que habla y las áreas de rostro que los bocadillos deben respetar. Después, el guion se escribe en el capítulo dentro de `:::page` (para una página completa) o `:::strip` (para una tira que flota dentro de un artículo), dividiendo la rejilla con una sintaxis compacta como `30 [30 | 20 | *] / *` y enumerando cada intervención en una línea (`editor: …`, `sfx: …`).

El motor rotula:index{term="rotulación"} todos los bocadillos a un cuerpo uniforme, forma siluetas ovaladas equilibradas, orienta el rabillo hacia la boca del hablante, une intervenciones consecutivas del mismo personaje en globos de doble lóbulo y **nunca encoge la letra** para forzar un texto largo. En ediciones árabes o japonesas (manga), invierte automáticamente el orden de lectura de derecha a izquierda —e incluso rotula en vertical— sin tocar una sola ilustración.

La tira de :ref{id="guide-strip"} se ha rotulado en vivo al componer este capítulo: las tres imágenes carecen de palabras y sus diálogos son tres líneas de Markdown.

:::strip{split="* | * | *" span=page placement=top caption="Tira rotulada automáticamente por Postext. Las tres ilustraciones sin texto se comparten entre idiomas; los bocadillos y la onomatopeya nacen de tres líneas en el Markdown de este capítulo." type=figure id=guide-strip}
::panel{art=strip-proof}
editor: ¡La traducción al alemán se pasa una línea en la página 212!
::panel{art=strip-screen}
designer: Tranquila: ajustamos el párrafo, no la página entera.
::panel{art=strip-book}
sfx: ¡PLAF!
:::

## Partituras musicales grabadas desde texto

La **notación musical**:index{term="notación musical"} también se escribe directamente en el capítulo mediante bloques delimitados, exactamente igual que un fragmento de código. Postext admite cuatro formatos estándar de la comunidad musical:

- **ABC:** compacto, legible y rapidísimo de teclear para melodías, métodos y cancioneros.
- :index{term="notación musical!ABC y MusicXML"}**MusicXML:** el formato de intercambio que exportan MuseScore, Dorico, Sibelius y Finale.
- **MEI:** el estándar académico para ediciones críticas y musicología.
- **Humdrum:** muy extendido en análisis armónico y repertorio coral.

Internamente, Postext utiliza **Verovio** (el motor de grabado de la Music Encoding Initiative) para grabar la partitura al ancho exacto de la columna, partir obras largas en sistemas que saltan de columna y de página sin cortar jamás un pentagrama y exportar cada nota como vector puro con texto alternativo accesible. Además, el grabador musical se carga bajo demanda solo cuando el libro contiene partituras, de modo que una novela nunca paga ese peso extra.

La melodía siguiente procede de seis líneas de notación ABC escritas en este mismo archivo:

```abc {alt="Melodía breve en sol mayor en compás de tres por cuatro"}
X:1
M:3/4
L:1/8
K:G
D2 | G2 B2 d2 | c2 A2 F2 | G4 B2 | A4 D2 | G2 B2 d2 | e2 c2 A2 | G6 |]
```

## Ejercicios y cuadernos: del papel al aula digital

:index{term="edición del profesor"}:index{term="solucionarios"}Componer manualmente un libro de texto con actividades es una de las tareas más propensas a errores: los huecos deben medir lo mismo para no delatar la solución, las opciones deben conservar el estilo de la colección, el solucionario final debe concordar con cada enunciado y la edición del profesor debe imprimir las respuestas en tinta destacada.

En Postext, cada actividad se escribe dentro de un bloque `:::exercise` … `:::`:index{term="ejercicios"} en un Markdown que cualquier docente comprende al instante. Una lista de casillas (`- [ ]` / `- [x]`) crea una pregunta de opción múltiple; las palabras entre dobles corchetes (`[[respuesta]]`) se convierten en huecos con renglón medido; las flechas (`A -> B`) construyen ejercicios de emparejar. La :ref{id="exercise-types"} resume las **doce clases de ejercicio** que soporta el motor, incluidas sopas de letras, crucigramas y operaciones aritméticas en columna generadas automáticamente.

Los tres bloques siguientes son ejercicios reales sobre esta guía. En PDF salen listos para responder a lápiz; en la vista HTML y en EPUB puedes contestarlos y comprobar tu acierto al instante:

:::exercise{level=1}
¿Qué elemento se define siempre en la configuración de Postext y nunca dentro del Markdown de un capítulo?

- [ ] El texto de los títulos y párrafos
- [x] El color de la banda de cada parte
- [ ] Qué figura menciona una oración
:::

:::exercise{bank level=2}
Completa las frases con el banco de palabras. Sobran dos términos:

1. Una figura flota al primer hueco libre tras su [[mención]].
2. El algoritmo Knuth–Plass evalúa el párrafo [[entero]].
3. Una página compuesta se apoya en una [[plantilla]].

::bank[margen | columna]
:::

:::exercise{level=2}
Relaciona cada formato de salida con su destino natural:

- PDF/X -> Imprenta profesional
- EPUB 3 -> Lector electrónico
- SCORM -> Plataforma educativa
:::

## Solucionarios, edición del profesor y cursos SCORM

:index{term="ejercicios!pistas y soluciones"}Todo ejercicio corregible genera su **solucionario** (con pistas `:::hint` y explicaciones `:::solution`). Un solo ajuste decide dónde aparecen las respuestas: ocultas, debajo, al final del capítulo, en un capítulo final `:::solutions` o superpuestas en color para producir una **edición del profesor** sin duplicar archivos.

En HTML y EPUB el alumno responde en pantalla con corrección inmediata y soporte para lectores de pantalla. Para plataformas como [Moodle](https://moodle.org), la vista **SCORM**:index{term="SCORM"} empaqueta el libro como curso estándar que registra páginas vistas, calificación e intentos manteniendo la maquetación impresa.

:::callout{type="try"}
Cambia a la vista **HTML** en la barra superior del Sandbox y responde a los tres ejercicios de esta página. Pulsa *Comprobar* para ver la corrección interactiva y vuelve luego a **PDF** para comparar la versión imprimible.
:::

## Cómo se escribe una tira de cómic en el Markdown

Aunque la tira de :ref{id="guide-strip"} parece obra de un rotulista, su código ocupa ocho líneas: `split` reparte el ancho en tres viñetas (`* | * | *`), `::panel` vincula cada dibujo sin texto y cada hablante toma su ancla:

```markdown {title="tira-ejemplo.md"}
:::strip{split="* | * | *" span=page}
::panel{art=strip-proof}
editor: ¡Se pasa una línea!
::panel{art=strip-screen}
designer: Ajustamos el párrafo.
::panel{art=strip-book}
sfx: ¡PLAF!
:::
```

:index{term="cómics!bocadillos y tipos"}Los tipos de bocadillo se eligen entre llaves junto al hablante —por ejemplo, `maya{whisper}:` para susurro, `maya{thought}:` para pensamiento, `maya{shout}:` para grito o `caption:` para un cartucho narrativo— sin tocar nunca la geometría del panel ni la imagen original.

## Cómo se escriben ejercicios con pistas y soluciones

Un bloque `:::exercise` admite nivel (`level=1..3`), iconos de actividad, banco de palabras `::bank[…]` y bloques opcionales `:::hint` (pista en pantalla) y `:::solution` (explicación para el solucionario):

```markdown {title="ejercicio-ejemplo.md"}
:::exercise{level=2}
Completa: un párrafo se corta [[entero]].

:::hint
Recuerda cómo trabaja Knuth–Plass.
:::

:::solution
Knuth–Plass evalúa todas las líneas
del párrafo antes de fijar los cortes.
:::
:::
```

## Publicar un libro educativo como curso en Moodle

Para equipos docentes y editoriales escolares, el salto del papel al aula virtual suele implicar maquetar dos veces el mismo temario. Con la exportación **SCORM** de Postext, el paquete generado conserva intacta la estética del libro —tipografías, figuras vectoriales, fórmulas matemáticas, partituras y páginas compuestas— mientras añade seguimiento estándar SCORM 1.2 / 2004: progreso de páginas visitadas, calificación ponderada de los ejercicios, control de reintentos y retroalimentación accesible por teclado y lector de pantalla.

:::callout{type="concept" title="Un solo manuscrito, cuatro productos editoriales"}
A partir de un único cuaderno en Markdown puedes entregar a la vez el **libro impreso del alumno**, la **edición impresa del profesor** con soluciones en color, el **EPUB 3 interactivo** y el **curso SCORM** para el aula virtual.
:::

## Personalizar estilos de cómic, música y ejercicios

Cada uno de estos tres formatos especiales hereda la personalidad visual de tu publicación a través de su bloque de configuración dedicado, sin necesidad de tocar ningún capítulo:

- **En cómics (`comics`):** defines la fuente y el cuerpo únicos de rotulación (`lettering`), los estilos de bocadillo (diálogo, pensamiento, susurro, grito y onomatopeya `sfx`), el grosor de las calles entre viñetas y la dirección artística (`artDirection: "rtl"` para manga).
- **En música (`scoreStyle`):** eliges la fuente de grabado musical (Bravura, Leland o Petaluma), el tamaño del pentagrama en milímetros, la numeración de compases y el espaciado entre sistemas.
- **En ejercicios (`exerciseStyles`):** personalizas la insignia numerada (cuadrada, redondeada o circular en el color de la parte), las marcas de opción múltiple (círculos, casillas o letras), el grosor de los renglones de hueco, los símbolos de dificultad y la caja del banco de palabras.

Así, un libro de idiomas, un método de solfeo o una colección de novela gráfica mantienen la misma coherencia estética que el resto del catálogo editorial.

## Lectura guiada en EPUB e importación musical

:index{term="cómics!lectura guiada EPUB"}Al exportar un cómic a EPUB 3 fijo, Postext aprovecha las coordenadas de cada viñeta para generar **lectura guiada (*Guided View*)**: en pantallas pequeñas el lector avanza viñeta a viñeta en el orden correcto (occidental o manga) sin hacer zoom manual.

De forma similar, las partituras de MuseScore, Dorico o Sibelius se guardan como recursos `score` en MusicXML o MEI, se citan con `:ref{id="…"}` y se numeran con pie propio y salto de sistemas automático.
