---
title: "Cortada a medida"
author: "Postext Cookbook"
---

# Cortada a medida {style="feature" kicker="Tipografía en un archivo" axes="wdth 25–151 · wght 100–1000 · opsz 8–144 · GRAD −200…150"}

:::paragraphs{style="standfirst"}
El grabador de punzones abría a mano cada cuerpo de un tipo, y no había dos iguales. Una fuente variable recupera esas diferencias en unos ejes que la maquetación puede fijar.
:::

## Cada cuerpo, su propia letra

En una fundición de tipos de plomo, un diseño nunca crecía ni encogía por pura geometría. Cada cuerpo se abría en sus propios punzones de acero, y el grabador ajustaba las proporciones al bajar por la escala. En cuerpo 6 las letras eran más anchas, con los blancos interiores más abiertos, los trazos finos más firmes y el espaciado más holgado, para que la letra menuda resistiera la ganancia de tinta en papel blando y se leyera con poca luz. En cuerpo 48 el mismo diseño se estrechaba y se ceñía, con perfiles afinados y remates precisos, porque a tamaño de rótulo saltaba a la vista cualquier torpeza del dibujo.

La fotocomposición y la primera tipografía digital abandonaron esos ajustes. Un único dibujo maestro se escalaba a todos los cuerpos, de modo que casi todas las fuentes digitales se dibujaron para texto corrido y se ampliaron para titulares, o se trazaron para carteles y se redujeron para pies. En ambos casos, un extremo de la escala quedaba forzado. Algunas fundiciones sacaron después cortes separados —Caption, Text, Subhead y Display—, pero pocas revistas adoptaron los cuatro: cada corte suponía otro archivo que licenciar, cargar y mantener sincronizado.

## Ejes en lugar de archivos

Las fuentes variables de OpenType 1.8 guardan un espacio de diseño continuo en vez de estilos aislados. El archivo declara sus ejes, cada uno con un mínimo, un valor por defecto y un máximo: **wght** (peso), **wdth** (anchura), **opsz** (tamaño óptico), **slnt** (inclinación) y los controles paramétricos que exponga el diseñador. Cualquier coordenada de ese espacio produce un estilo por interpolación entre los maestros de las esquinas, y una instancia con nombre como Italic o Condensed Bold no es más que una coordenada etiquetada.

Roboto Flex, dibujada por Font Bureau para Google, reúne trece ejes en un archivo latino. Junto al peso, la anchura y el tamaño óptico incluye **GRAD** (grado), que engrosa o aclara los trazos sin variar el ancho de avance de cada letra. Una línea en blanco sobre negro, o impresa en papel sin estucar muy absorbente, gana peso óptico sin volver a cortar ni un renglón. Su tamaño óptico abarca de 8 a 144, y su anchura va de 25 a 151.

:::paragraphs{style="quote"}
En cuerpo 6 las letras eran más anchas, los blancos más abiertos y el espaciado más holgado.
:::

## El tamaño óptico sigue al texto

Todos los glifos de estas dos páginas salen de ese único archivo. El texto corrido va en cuerpo 9 con la anchura por defecto, sin tamaño óptico manual: el motor ajusta **opsz** al cuerpo en píxeles CSS, igual que los navegadores, tomando el texto del extremo de lectura (opsz 12) y el titular de 96 pt del extremo de rótulo (opsz 128). **Las negritas del texto** usan el peso 700 del mismo archivo; el titular fija anchura 25 y peso 1000; la entradilla, anchura 151 y peso 300; las citas llaman a la instancia Italic ensanchada a 112.

En papel, el lector recibe contornos fijos. Como el PDF no admite tablas variables con fiabilidad en todos los visores, el exportador corta con HarfBuzz una instancia estática para cada estilo, peso y tamaño óptico, fijando cada eje exactamente en las coordenadas medidas. Cada línea se parte en el PDF donde se partió en pantalla.

## Dónde compensa

El tamaño óptico rinde más en los extremos de una publicación. Las notas, las celdas de tabla y los pies ganan el ritmo abierto de un corte de texto, mientras los titulares grandes pierden el espaciado basto de una letra ampliada. La anchura ofrece la segunda palanca: un titular condensado encaja en una columna estrecha sin perder presencia, y una entradilla ancha llena la medida sin forzar el interletrado. Al compartir esqueleto y terminaciones, todo el pliego mantiene unidad visual.

| Rol | Variación | Ejes | Pt |
|---|---|---|---|
| Titular | Flex Headline | wdth 25, wght 1000 | 96 |
| Entradilla | Flex Standfirst | wdth 151, wght 300 | 13 |
| Cuerpo | Roboto Flex | opsz auto, wght 400/700 | 9 |
| Cita | Flex Quote | Italic, wdth 112 | 15 |
| Antetítulo | Flex Kicker | wdth 50, GRAD 150 | 9 / 11 |

El coste está en la descarga inicial. El archivo latino variable de Roboto Flex ronda los 320 KB, varias veces un corte estático, pero sustituye a media docena de archivos y el escritor PDF reduce cada instancia a los glifos que realmente se imprimen.

:::paragraphs{style="quote"}
Un punto de ese espacio es un estilo, y una instancia con nombre es un punto al que el diseñador puso nombre.
:::

## Cómo elegir los valores

Empieza por el texto corrido: deja **wght** y **opsz** libres para que las negritas y los distintos cuerpos se resuelvan solos, y fija únicamente los ejes que cada estilo cambia a propósito. La anchura y el grado viajan con seguridad entre jerarquías porque preservan el pulso de la familia. La inclinación funciona como cursiva solo en familias construidas para ello, como Roboto Flex. Conviene probar siempre los extremos impresos: una anchura de 25 a 96 pt sostiene una apertura de revista, pero a 9 pt se cierra en una empalizada de astas verticales.

:::callout{type="specimen"}
**Peso frente a grado:** subir **wght** ensancha los blancos laterales y reajusta párrafos, lo que conviene a títulos y énfasis. Subir **GRAD** añade tinta dentro del mismo ancho de avance, oscureciendo antetítulos y etiquetas sin mover ni un corte de línea.
:::

:::paragraphs{style="colophon"}
Compuesto en Roboto Flex (SIL OFL 1.1) · Cinco estilos desde un archivo variable · Recetario Postext Nº 249.
:::
