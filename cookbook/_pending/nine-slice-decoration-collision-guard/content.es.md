::::page{template="plaque-sheet" id="plaque-sheet" label="Lámina I" series="Archivo de herbario"}

# Esquinas nítidas en marcos que crecen

:::frame{slot="summary"}
## Resumen breve

Un único mapa de bits de 160 × 160 px respalda todos los recuadros de esta lámina. Como `fit: 'slice'` fija los cuatro medallones de esquina a 15 pt exactos, esta banda corta conserva las esquinas cuadradas sin deformarse.
:::

:::frame{slot="notes"}
## Descripción ampliada de campo

Cuando el editor añade un párrafo completo —o traduce el texto a un idioma más extenso—, el marco crece en altura para alojar su contenido. Un escalado convencional estiraría los adornos de las esquinas hasta deformarlos. El modo de nueve cortes divide la imagen en nueve parches: las cuatro esquinas quedan fijas en 15 × 15 pt, los bordes superior e inferior se estiran solo en horizontal, los laterales solo en vertical y el centro de pergamino cubre el interior sin costuras.

Al exportar a PDF, el mapa de bits se incrusta una sola vez como un único XObject de imagen y se recorta en los nueve destinos, manteniendo el tamaño del archivo al mínimo aunque varios marcos reutilicen el mismo recurso.
:::

:::frame{slot="checklist"}
## Modo de bordes repetidos

Al indicar `edges: 'repeat'`, las tiras laterales se repiten en mosaico en lugar de estirarse: ideal para marcos cosidos, punteados o con motivos geométricos.
:::

::::

::::page{template="guarded-sheet" id="guarded-sheet" label="Lámina II" series="Archivo de herbario"}

# Proteger una ilustración móvil frente al pie fijo

:::frame{slot="entry"}
## Notas de espécimen · *Laurus nobilis*

Recolectado en laderas calizas costeras abrigadas a 240 m de altitud. Hojas lanceoladas brillantes de 6 a 10 cm, muy aromáticas al frotarlas; pequeñas umbelas de flores amarillo verdosas a comienzos de primavera que maduran en drupas oscuras hacia el otoño.

El sello botánico situado justo debajo de este marco está anclado a `#entry` (`edge: 'below'`) y declara `avoidOverlapWith: ['footer-band']`. Mientras el texto deje holgura suficiente sobre el margen inferior, la página compila sin avisos. Si una traducción posterior o una edición alarga el recuadro hasta empujar el sello sobre la banda azul del pie, Postext emite `decorationPairOverlap` indicando el área de solape y el desplazamiento mínimo necesario en milímetros y puntos.
:::

:::frame{slot="caption"}
**Vigilancia de solapes activa**

`specimen-stamp` vigila a `footer-band` en coordenadas finales de hoja en Canvas, PDF, CLI y el panel de comprobaciones del Sandbox.
:::

::::
