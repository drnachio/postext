# Escribir en Markdown editorial {#markdown lead="Todo este libro está escrito en texto plano con un puñado de extensiones limpias y legibles. Se edita cómodamente en cualquier editor, vive en Git sin fricciones y expresa qué es cada pieza del texto, nunca en qué milímetro cae." summary="Sintaxis básica, extensiones editoriales, citas, recuadros, código y buenas prácticas"}

Antes de explorar los entresijos tipográficos del motor conviene dominar el lenguaje con el que te comunicas con él: el **Markdown enriquecido de Postext**:index{term="Markdown enriquecido"}. Si ya has escrito alguna vez un archivo `README` o notas en Markdown, conoces más de la mitad del camino. Las extensiones que añade Postext responden siempre a una misma filosofía: incorporar aquello que todo libro real necesita —figuras numeradas, notas al pie, recuadros, índices, fórmulas o ejercicios— manteniendo el texto perfectamente legible incluso sin previsualizarlo.

La :ref{id="markdown-to-page"} muestra de un vistazo esta traducción directa: cada marca sencilla que escribes en el archivo `.md` despierta una regla concreta de la configuración y se transforma automáticamente en un elemento maquetado de la página.

## La base: Markdown claro y limpio

Para el cuerpo habitual de un libro basta con el repertorio clásico:

- **Títulos de seis niveles** (`#` a `######`): reservan el nivel `#` para el título de cada capítulo y `##`, `###` para sus secciones. La jerarquía real del texto alimenta automáticamente el índice general y las cabeceras vivas.
- **Énfasis en línea:** negrita con `**doble asterisco**`, cursiva con `_guion bajo_` o `*asterisco*`, énfasis combinado con `***triple asterisco***`, código en línea entre acentos graves, superíndice con `^texto^`, subíndice con `~texto~` y tachado con `~~texto~~`. Si necesitas imprimir literalmente alguno de estos símbolos (como `\$25`), antepón una barra invertida (`\*`).
- **Listas y citas:** listas con viñetas (`-`) o numeradas (`1.`) anidadas hasta cinco niveles usando dos espacios por nivel, y citas en bloque con `>`. Un detalle importante: las listas conservan el número con el que empiezan y cada elemento se escribe en una sola línea.
- **Líneas en blanco entre bloques:** separa siempre con una línea en blanco los párrafos de las listas, los bloques delimitados, las citas y las directivas. Así el analizador distingue sin ambigüedad dónde acaba cada bloque.

:::callout{type="concept" title="Qué NO es Markdown de Postext"}
A diferencia de CommonMark o GitHub Flavored Markdown, Postext **no usa tablas con barras verticales (`|`), ni HTML incrustado, ni imágenes en línea `![](...)`, ni reglas `---`**. Las tablas y figuras son *recursos* reutilizables con pie, numeración y colocación propia, citados con `:ref` o insertados con `::resource` para compartirlos entre varias ediciones sin tocar el texto ni duplicar imágenes.
:::

## Extensiones editoriales: la caja de herramientas completa

Un libro necesita expresar mucho más que párrafos y viñetas. La :ref{id="document-format"} reúne todas las extensiones disponibles en una sola tabla de referencia, organizadas en cuatro familias fáciles de recordar:

1. :index{term="referencias cruzadas"}**Atributos en títulos (`{…}`).** Al final de cualquier título puedes añadir un identificador para referencias cruzadas (`{#engine}`), un estilo de apertura (`{style="cover"}`), una entradilla (`{lead="…"}`), un resumen para el índice (`{summary="…"}`) o indicar `{toc="false"}` si no debe figurar en el sumario.
2. :index{term="saltos de página (:::pagebreak)"}:index{term="espacio vertical (:::space)"}:index{term="directivas de bloque"}**Directivas de bloque (`:::nombre`).** Una línea independiente que ejecuta una acción estructural en ese punto: `:::toc` genera el índice general, `:::index` compone el índice analítico, `:::pagebreak` añade un salto de página con paridad opcional, `:::columnbreak` salta de columna y `:::space{lines=2}` abre espacio vertical exacto en líneas de rejilla —nunca apiles líneas en blanco extra para crear aire—.
3. :index{term="contenedores delimitados"}**Contenedores delimitados (`:::bloque` … `:::`).** Envuelven varios párrafos con un rol editorial propio: `:::callout` abre recuadros, `:::part` inicia una portadilla y cambia el color de parte, `:::paragraphs` cambia el estilo de un grupo de párrafos, `:::columns` equilibra varias columnas, `:::verse` respeta cada verso, `:::exercise` crea actividades y `::::page` define una página compuesta.
4. :index{term="versalitas (:smallcaps)"}**Marcas en la línea (`:marca[…]`).** Enriquecen palabras concretas sin cortar el flujo: `:chip[Esc]` dibuja una tecla, `:chip[activo]{style="state"}` muestra un estado, `:mark[idea esencial]` resalta texto con banda de color, `:swatch` inserta una muestra cromática :swatch{color="#2b4acb"} en línea, `:smallcaps[Siglo XXI]` aplica versalitas auténticas y `:tab` alinea columnas con tabuladores. Todas las marcas heredan su tipografía y contraste de la configuración central, por lo que basta cambiar un tono en la paleta para actualizar decenas de menciones en el libro entero.

## Citar figuras, tablas, capítulos y bibliografía

Una de las ideas más potentes de Postext es que **nunca colocas una figura a mano en medio de una frase**. Las imágenes, diagramas SVG, tablas y vídeos se declaran como *recursos* con un identificador único, y en el Markdown basta con mencionarlos con `:ref{id="…"}`.

La primera vez que aparece `:ref{id="markdown-to-page"}` en el capítulo, el motor hace dos cosas a la vez: imprime su etiqueta numerada (*Figura 3.1*) con el color de parte y programa el recurso para que flote hasta el primer hueco libre posterior a esa frase. Si vuelves a mencionarlo dos párrafos después, solo imprime la etiqueta sin duplicar la imagen. Si un recurso debe ir exactamente en un punto fijo (un ornamento o una pequeña tabla sin numerar), usa `::resource{id="…"}` en su propia línea.

:index{term="bibliografía (CSL)"}La misma marca `:ref` sirve para **referencias cruzadas** a cualquier capítulo o sección que lleve un identificador como `{#engine}`: `:ref{id="engine"}` imprime su número y título, y con `style="page"` imprime el número de página actualizado automáticamente (*véase la página 10*). Para trabajos académicos, Postext admite además citas bibliográficas al estilo Pandoc (`[@knuth1984]`), formateadas con CSL y reunidas al final mediante `:::bibliography`.

## Notas al pie, enlaces en papel, matemáticas y código

- **Notas al pie:** escribe `[^id]` junto a la palabra que anotas y define el texto más abajo en el capítulo con `[^id]: Texto de la nota.` El motor numera las notas en orden de lectura y las ancla al pie de la misma columna donde aparecen.
- :index{term="enlaces con QR en papel"}**Enlaces pensados para papel y pantalla:** escribe siempre enlaces estándar `[texto](https://…)`. En HTML y EPUB funcionan como hipervínculos normales; en papel y PDF, la configuración `links.print` puede convertirlos automáticamente en notas al pie con la URL abreviada y un código QR escaneable, sin ensuciar tu redacción con direcciones largas.
- **Matemáticas en sintaxis LaTeX:** las fórmulas en línea van entre signos de dólar (`$a^2 + b^2 = c^2$`) y las ecuaciones centradas entre dobles signos (`$$…$$`), dibujadas como vectores nítidos en todas las salidas.
- :index{term="código resaltado"}**Bloques de código:** usa tres acentos graves con el lenguaje y atributos opcionales de título, numeración de líneas y resaltado. Nada dentro del bloque se interpreta como Markdown, así que no hace falta escapar caracteres; además, el resaltado léxico integrado cubre más de treinta lenguajes con contraste WCAG verificado en papel y pantalla:

```js {title="libro.js" lineNumbers highlight="4"}
import { openBundle, buildBundle }
  from 'postext';

const doc = await openBundle('g.postext');
const vdt = await buildBundle(doc, {
  locale: 'es',
});
console.log(vdt.pages.length);
```

Los colores de sintaxis, el fondo del bloque y los números de línea se configuran una sola vez en `codeStyle`, de modo que todos los listados del libro comparten el mismo contraste accesible.

## Cinco hábitos para escribir a favor del motor

Escribir para un motor editorial requiere cambiar un par de costumbres heredadas de los procesadores de texto:

1. **No insertes saltos de línea manuales ni espacios múltiples** para «arreglar» cómo cae una frase; deja que el cortador de párrafos y los tabuladores hagan su trabajo.
2. **Respeta los niveles de título en orden** (`#`, luego `##`, luego `###`): no saltes de `#` a `####` solo porque te guste más un tamaño pequeño.
3. **Usa `:::space` en lugar de apilar líneas en blanco** cuando quieras una pausa visual deliberada entre escenas o antes de una firma.
4. **Describe cada imagen con texto alternativo (`altText`)**: mejora la accesibilidad del PDF/UA y del EPUB sin esfuerzo extra.
5. **Confía en el panel Revisión:** si olvidas cerrar un recuadro, escribes un `:ref` inexistente o dejas una nota huérfana, el motor te señalará la línea exacta antes de publicar.

:::callout{type="try" placement="top"}
En el panel **Texto**, añade un bloque `:::callout{type="concept"}` con una frase tuya al final de esta sección, seguido de `:::` en una línea aparte. Verás aparecer la tarjeta con su fondo tintado y título en el color de la parte al instante.
:::

## Ejemplo completo: un capítulo real de arriba abajo

Para fijar todo lo aprendido, observa cómo se combinan los bloques más habituales en un capítulo breve y perfectamente válido. Fíjate en que hay siempre una línea en blanco alrededor de cada bloque y ni una sola coordenada visual escrita a mano:

```markdown {title="01-luz.md"}
# La luz y el color {
  lead="Cómo percibe el ojo el espectro."
}

El experimento de :ref{id="prisma"} mostró
que la luz blanca reúne varios colores[^1].

:::callout{type="concept"}
La longitud de onda se mide con $\lambda$.
:::

[^1]: Newton publicó sus ensayos en 1704.
```

## Errores habituales al empezar (y su solución)

Cuando vienes de editores tradicionales de Markdown, hay cuatro tropiezos frecuentes fáciles de evitar desde el primer día:

- **Pegar una lista o un bloque bajo un párrafo sin línea en blanco:** el analizador lo absorberá dentro del párrafo anterior. Deja siempre una línea vacía antes y después de cada lista, recuadro o fórmula `$$`.
- **Escribir párrafos que empiezan por un año seguido de punto** (como `1978. Knuth publicó…`): Markdown lo interpreta como una lista numerada. Redacta la frase de otro modo o antepón el carácter invisible `U+2060`.
- **Usar guiones en lugar de rayas para diálogos:** un guion corto seguido de espacio (`- Hola`) crea una lista con viñeta; en narrativa española usa siempre la raya tipográfica (`—Hola`).
- **Escribir tablas con barras verticales (`|`):** en Postext las tablas son recursos estructurados en JSON o editables desde el panel **Recursos**, lo que permite fusiones, estilos globales y división automática entre páginas.
- **Mezclar varios capítulos en un solo archivo gigante:** dividir el libro en un archivo Markdown por capítulo acelera la composición incremental, facilita las revisiones con Git y permite abrir cada capítulo con su propio estilo o paridad.

:::callout{type="concept" title="Un solo texto para todas las salidas"}
Si mantienes tu Markdown limpio de trucos visuales —sin saltos de línea forzados ni espacios manuales—, ese mismo archivo producirá sin retoques un libro impreso impecable, una web legible en móvil y un EPUB fluido accesible.
:::

Con el lenguaje de escritura dominado, en la Parte II pasamos al oficio tipográfico clásico: cómo el motor esculpe cada línea, equilibra columnas enfrentadas y gobierna libros multilingües complejos.
