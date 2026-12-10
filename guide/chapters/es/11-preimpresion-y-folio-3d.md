# Preimpresión, acabados y el libro en 3D {#press lead="Una imprenta hace preguntas muy distintas a las de una pantalla: si las imágenes tienen resolución suficiente, si el negro del texto imprime en una sola plancha, si hay tintas metálicas o troqueles y cuánto mide el lomo real. Postext lo resuelve todo y te deja sostener el libro en 3D antes de imprimir una sola hoja." summary="Revisión, contraste, color CMYK/ICC, tintas planas, troqueles, cubierta, PDF/X y Folio 3D"}

:index{term="tintas planas (PANTONE)"}Entre un archivo que luce bien en el monitor y un pliego listo para entrar en máquina median detalles técnicos críticos. Un texto negro compuesto en cuatro tintas (CMYK) produce halos borrosos al menor desajuste de registro; una fotografía a 90 puntos por pulgada se ve aceptable en pantalla pero empastada sobre papel estucado; una banda sin sangrado deja un molesto filo blanco cuando la guillotina corta el libro. Postext incorpora todas las comprobaciones y herramientas de **preimpresión profesional** directamente en el motor y en el Sandbox.

En este capítulo recorremos ese último tramo hacia el taller: desde las auditorías automáticas de integridad y contraste hasta la conversión de color con perfiles ICC, las tintas planas metálicas, los troqueles, el cálculo automático del lomo y la inspección física del ejemplar en Folio 3D.

## Revisión continua, contraste y preflight

:index{term="Revisión y preflight"}Mientras editas, el panel **Revisión** (y el comando `postext check` en terminal) analiza el libro completo en segundo plano y agrupa tres familias de controles:

- **Integridad y maquetación:** detecta referencias `:ref` rotas, fuentes que carecen de algún carácter del texto, desbordes en marcos de páginas compuestas, saltos de nivel en títulos, líneas excesivamente flojas y texto editorial colado accidentalmente en la configuración.
- :index{term="contraste WCAG"}**Accesibilidad y contraste WCAG:** calcula la relación de contraste de cada pareja de texto y fondo —en cuerpo, epígrafes, recuadros, tablas y código—, distingue el mínimo AA del nivel AAA para texto pequeño y avisa si un trazo fino sobre un fondo coloreado compromete la legibilidad.
- **Preflight de imprenta:** antes de exportar el PDF final comprueba que todas las fotografías alcancen la resolución mínima en su tamaño impreso (por defecto 300 ppp; aviso bajo 150 ppp), que ninguna imagen quede en espacio RGB sin convertir cuando el destino es CMYK, que las bandas a sangre sobresalgan al menos 3 milímetros del corte y que no existan líneas capilares demasiado delgadas para la plancha.

## Color CMYK, tintas planas y acabados especiales

:index{term="negro puro (K100)"}:index{term="PDF!PDF/X-1a y PDF/X-4"}:index{term="color CMYK y perfiles ICC"}Los colores que diseñamos en pantalla se describen en RGB, pero una imprenta offset o digital trabaja con tintas físicas. Postext convierte el libro mediante perfiles **ICC reales** (como *FOGRA39* en Europa o *SWOP* en Norteamérica), gestiona el **negro puro (`K = 100 %`)** con sobreimpresión controlada en el texto corrido para evitar halos, y genera PDF compatibles con los estándares **PDF/X-1a** y **PDF/X-4** listos para entrega directa a taller.

Más allá de la cuatricromía, la paleta soporta **tintas planas** (*spot inks*, como los catálogos Pantone) y **acabados especiales**:

- **Tintas metálicas y estampación (*foil*):** en esta misma guía, el color oro (`#d8a21b`) está declarado como `PANTONE 871 C` con acabado metálico. En pantalla lo ves como un amarillo ocre limpio; en el PDF/X viaja en su propia plancha `Separation`, y en la vista Folio 3D brilla como oro real al girar el libro bajo la luz.
- :index{term="barniz selectivo"}**Barniz selectivo (brillo, satinado o mate), tinta blanca sobre papeles oscuros y tintas fluorescentes:** se declaran en la paleta o en la cubierta y se inspeccionan plancha a plancha en la vista previa de separaciones del Sandbox, incluida la impresión económica a **dos tintas** (negro más un único color corporativo).

## Troqueles y pliego completo de cubierta

Algunos libros —álbumes infantiles, catálogos de arquitectura, ediciones de diseño— perforan físicamente el papel con un **troquel**:index{term="troqueles"}. En Postext las formas de troquel viven en `dieCuts.shapes` y el capítulo solo las nombra con `:::diecut{die="ventana"}`. Como muestra :ref{id="die-cut"}, el motor hace que el texto esquive automáticamente el hueco, refleja el recorte en espejo sobre el reverso de la hoja, añade la plancha técnica `CutContour` en el PDF de imprenta y muestra en Folio 3D el agujero atravesando tantas hojas como correspondan.

:index{term="cubierta y lomo automático"}Para la encuadernación, el sistema de **cubierta de imprenta** (`production` + `cover` + `cover.md`) compone el pliego plano completo que muestra :ref{id="print-cover-imposition"}: contracubierta, solapas, marcas de plegado, sangrado, barnices y un **lomo calculado automáticamente** a partir del número exacto de páginas del libro y del calibre real del papel elegido. Si cambias el papel o añades veinte páginas al manuscrito, el ancho del lomo y la posición del texto del lomo se recalculan solos, y puedes mantener versiones distintas (por ejemplo, *Rústica* y *Cartoné*) con su propio ISBN, código de barras y especificaciones técnicas dentro del mismo proyecto.

## El libro como objeto físico: la vista Folio 3D

Una maquetación es un conjunto de planos en dos dimensiones, pero un libro terminado es un objeto tridimensional con peso, textura y luz. La vista **Folio 3D**:index{term="Folio 3D"} (`postext-folio`) —construida sobre WebGL2— toma exactamente las mismas páginas que acabas de maquetar y las encuaderna sobre una mesa virtual en tiempo real.

:index{term="Folio 3D!lupa"}:index{term="papeles físicos (Folio)"}En Folio puedes pasar páginas una a una arrastrando la esquina, observar la curvatura real de las hojas cerca del lomo, activar la lupa de cuentahílos para inspeccionar una tipografía o un microtexto, reproducir vídeos directamente sobre la hoja y comprobar si una ilustración cruza bien el medianil. La :ref{id="paper-stocks"} resume los **siete papeles físicos** que simula Folio —desde un papel Biblia de 40 g/m² hasta un cartón rígido de 1250 g/m²—: cada uno modifica la opacidad, el brillo superficial y el grosor real del bloque de hojas.

:index{term="cuadernillos (:::paper)"}También puedes elegir entre encuadernación en rústica (*perfect*), cartoné de lomo plano o redondo, espiral, grapa o libro de cartón, intercalar cuadernillos en otro papel distinto mediante `:::paper{…}` (por ejemplo, unas láminas fotográficas en estucado brillo dentro de una novela en ahuesado) y ajustar la mesa y la iluminación de estudio para ver cómo reaccionan los barnices y las tintas metálicas al mover el libro.

:::callout{type="try"}
Pulsa la pestaña **Folio 3D** en la barra superior del Sandbox. Arrastra una esquina para pasar páginas, inclina el libro con el botón derecho y fíjate en el brillo metálico del oro `PANTONE 871 C` sobre la portada y los filetes de esta guía. Después abre **Diseño › Folio** y cambia el papel a *Ahuesado de volumen* para notar al instante cómo cambia el grosor del lomo, la opacidad de la hoja y el tacto visual del ejemplar.
:::

## Lista de control antes de enviar un PDF/X a imprenta

Cuando termines el diseño y vayas a entregar el arte final a taller, repasa estos cinco puntos desde **Exportar › Preparación para imprenta** o con `postext pdf --pdfx`:

1. **Perfil de color e intento de conversión:** selecciona el perfil ICC que pide tu imprenta (*FOGRA39* para papel estucado europeo, *PSO Uncoated* para papel sin estucar o *GRACoL* en América) y confirma que el límite total de tinta (*TAC*) no supere el máximo recomendado.
2. **Sangrado y marcas de corte:** activa `page.cutLines` y verifica que las portadillas, cubiertas, bandas de apertura y láminas a sangre se extiendan 3 mm más allá del corte final.
3. **Negro puro en texto corrido:** comprueba en la tabla de tintas que el texto principal separa exclusivamente en la plancha `K` con sobreimpresión, evitando texto negro compuesto en cuatro planchas.
4. **Separaciones de tintas planas y barnices:** abre el inspector de tintas del Sandbox y activa o desactiva cada plancha (C, M, Y, K y `PANTONE 871 C`) para verificar que solo los elementos previstos viajan en la tinta especial.
5. **Pliego de cubierta y calibre real:** exporta el pliego con `postext cover` tras fijar el papel real en `folio.paper` para que el ancho del lomo coincida al décimo de milímetro con la encuadernación definitiva.

## Declarar tintas metálicas y barnices en la configuración

En Postext, una tinta plana con acabado especial se declara directamente en la paleta corporativa; así cada elemento que usa ese token hereda automáticamente la plancha en el PDF/X y el brillo físico en Folio 3D:

:::callout{type="syntax" title="Tinta plana metálica en la paleta"}
```json
{
  "id": "gilt",
  "value": {
    "hex": "#d8a21b",
    "model": "spot",
    "spot": {
      "name": "PANTONE 871 C",
      "cmyk": { "c": 15, "m": 38,
                "y": 100, "k": 3 },
      "finish": { "kind": "metallic" }
    }
  }
}
```
:::

## Intercalar papeles y usar Folio 3D desde código

Para añadir un cuadernillo fotográfico o unas hojas de guarda en otro papel dentro del mismo libro, basta rodear ese pasaje con `:::paper` indicando tipo y gramaje (por ejemplo, `coatedGloss` de 170 g/m²): en Folio 3D verás cambiar el brillo y el grosor al pasar exactamente a esas hojas. Y si quieres mostrar una vista previa 3D interactiva en tu tienda editorial o catálogo en línea, el paquete independiente `postext-folio` monta cualquier archivo `.postext` en unas pocas líneas de JavaScript sobre WebGL2.

:::callout{type="concept" title="¿PDF/X-1a o PDF/X-4 para tu imprenta?"}
Elige **PDF/X-4** siempre que tu imprenta trabaje con flujos modernos: conserva transparencias nativas, capas y colores con perfil ICC incrustado. Recurre a **PDF/X-1a** solo cuando un taller clásico exija transparencias aplanadas y cuatricromía CMYK estricta; Postext genera ambos estándares sin tocar tu libro.
:::

## Prueba en pantalla (*soft-proofing*) y encuadernaciones 3D

:index{term="prueba en pantalla (soft-proofing)"}El Sandbox ofrece una **prueba en pantalla** compartida entre Canvas y Folio 3D que simula el blanco del papel, el negro real sobre papel sin estucar y la gama del perfil ICC elegido, permitiendo aislar cada plancha (C, M, Y, K y tintas planas) antes de imprimir.

:index{term="Folio 3D!encuadernaciones"}Folio 3D reproduce cinco sistemas de encuadernación reales según `production` y `folio`: **rústica fresada**, **cartoné** (lomo plano o redondeado), **grapa al caballete**, **espiral** y **libro de cartón**, revelando al instante cómo reaccionan el barniz brillo y el oro metálico al cambiar la luz.

Antes de aprobar la tirada definitiva, revisa también la apertura real cerca del lomo, comprueba con la lupa integrada que los pies y microtextos son legibles a escala 1:1 y descarga el PDF de cubierta con las marcas de plegado ya calculadas para tu encuadernador.

### Cierre y archivo del arte final

Antes de confirmar el pedido al taller, ejecuta **Revisión** con el perfil de preflight activo hasta dejar cero alertas y archiva junto al PDF/X definitivo el paquete `.postext` completo con sus fuentes y recursos: así cualquier reimpresión o traducción futura reproducirá exactamente el mismo ejemplar.
