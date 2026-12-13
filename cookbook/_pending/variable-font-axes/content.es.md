---
title: "Cortada a medida"
author: "Postext Cookbook"
---

# Cortada a medida {style="feature" kicker="Tipografía en un archivo"}

:::paragraphs{style="standfirst"}
El grabador de punzones abría a mano cada cuerpo de un tipo, y no había dos iguales. Una fuente variable recupera esas diferencias en unos ejes que la maquetación puede fijar.
:::

## Cada cuerpo, su propia letra

En una fundición de tipos de plomo, un diseño no crecía ni encogía. Cada cuerpo se grababa en sus propios punzones, y el grabador cambiaba las letras sobre la marcha. En cuerpo 6 eran más anchas, con los blancos interiores más abiertos, los trazos finos más gruesos y el espaciado más holgado, para que el texto aguantase la ganancia de tinta en papel blando y se leyera con la vista cansada. En cuerpo 48 el mismo diseño era más estrecho y más apretado, con perfiles tan finos como permitía el metal, porque a ese tamaño se notaba cualquier defecto del dibujo.

La fotocomposición, y después la tipografía digital, abandonaron esas diferencias. Un único dibujo maestro se escalaba a todos los cuerpos, y la mayoría de las fuentes digitales se dibujan para texto y se amplían para los titulares, o se dibujan para rótulos y se reducen para los pies. En los dos casos, un extremo de la escala queda mal. Algunas familias vendieron cortes separados llamados Caption, Text, Subhead y Display para recuperar la práctica, pero pocos libros los usaron: cada corte era otra fuente que licenciar, cargar y mantener al día.

## Ejes en lugar de archivos

Las fuentes variables de OpenType 1.8 guardan un espacio de diseño en lugar de estilos sueltos. Una fuente declara sus ejes, cada uno con un intervalo y un valor por defecto: peso (wght), anchura (wdth), tamaño óptico (opsz), inclinación (slnt) y los demás que registre su diseñador. Un punto de ese espacio es un estilo, y la fuente lo dibuja interpolando entre los maestros que el diseñador trazó en las esquinas. Una instancia con nombre, como Italic o Condensed Bold, es solo un punto al que el diseñador puso nombre.

Roboto Flex, dibujada por Font Bureau para Google, tiene trece ejes. Además de los habituales tiene un grado (GRAD), que cambia el grosor de los trazos sin cambiar la anchura de la letra, así que una línea en blanco sobre negro o en un papel áspero se oscurece o se aclara sin volver a cortar ni una línea. Su tamaño óptico va de 8 a 144, y su anchura, de 25 a 151.

:::paragraphs{style="quote"}
En cuerpo 6 las letras eran más anchas, los blancos más abiertos y el espaciado más holgado.
:::

## El tamaño óptico sigue al texto

Esta página está compuesta con ese único archivo. El texto va en cuerpo 9 con la anchura por defecto de la fuente, y nadie eligió su tamaño óptico: la maquetación pone el eje opsz al tamaño del texto, como hace un navegador, de modo que el cuerpo sale del extremo de texto del eje y el titular, del extremo de rótulo. La negrita del texto es el peso 700 del mismo archivo; el titular es anchura 25 y peso 1000; la entradilla, anchura 151 y peso 300; la cita destacada, la instancia Italic un poco más ancha.

Lo que el lector ve impreso es un juego de estilos fijos. El PDF no admite una fuente variable, así que incrusta una instancia estática por cada estilo, peso y cuerpo que usan las páginas, escrita desde el archivo variable con sus ejes fijados. Las páginas se miden con los mismos valores, de modo que una línea se corta en el PDF donde se cortó en pantalla.

## Dónde compensa

El tamaño óptico importa sobre todo en los extremos de la escala. Los pies, las notas y la letra pequeña de una tabla ganan el espaciado abierto de un corte de texto, y los titulares grandes pierden el espaciado basto de uno ampliado. La anchura es la otra palanca: un titular estrecho cabe en una columna angosta sin bajar el cuerpo, y una entradilla ancha llena una línea corta sin espaciar letras. Todo sale de una familia, así que los estilos coinciden en proporciones y detalles.

El coste está en el archivo. El archivo latino de Roboto Flex pesa unos 320 KB, varias veces un estilo estático, pero sustituye a todos ellos, y el PDF guarda solo los glifos que usa cada instancia.

:::paragraphs{style="quote"}
Un punto de ese espacio es un estilo, y una instancia con nombre es un punto al que el diseñador puso nombre.
:::

## Cómo elegir los valores

Parte del texto: deja el peso y el tamaño óptico a la maquetación y nombra solo lo que cambia el diseño. La anchura y el grado se pueden variar sin riesgo entre estilos. La inclinación se lee como cursiva solo en las familias dibujadas para ello, y Roboto Flex lo está. Prueba los valores extremos impresos antes de decidirte: una anchura de 25 en cuerpo 96 es un titular; en cuerpo 9 es una pared de verticales.
