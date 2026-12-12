:::terms
uv:
  short: UV
  long: ultravioleta
par:
  short: PAR
  long: radiación fotosintéticamente activa
  description: La luz entre 400 y 700 nm, la banda que la hoja usa para fabricar azúcar.
led:
  short: LED
  long: diodo emisor de luz
  shortPlural: LED
  longPlural: diodos emisores de luz
anova:
  short: ANOVA
  long: análisis de la varianza
chlorophyll:
  term: clorofila
  description: El pigmento verde de la hoja, que absorbe la luz roja y la azul y refleja la verde.
absorbance:
  term: absorbancia
  description: Cuánta luz absorbe una muestra a una longitud de onda, en escala logarítmica.
  seeAlso: beer-lambert
beer-lambert:
  term: ley de Beer-Lambert
  sort: Beer-Lambert, ley de
  description: La regla según la cual la absorbancia crece en proporción a la concentración del pigmento y a la longitud del camino de la luz.
cuvette:
  term: cubeta
  description: Un tubo pequeño de sección cuadrada, de vidrio o de plástico, que sostiene la muestra en el haz de luz.
spectrophotometer:
  term: espectrofotómetro
  description: Un instrumento que mide la absorbancia de una muestra a cada longitud de onda.
  see: absorbance
lambda:
  symbol: "*λ*"
  sort: lambda
  description: Longitud de onda
  unit: nm
A:
  symbol: "*A*"
  description: Absorbancia
  unit: sin unidad
epsilon:
  symbol: "*ε*"
  sort: epsilon
  description: Coeficiente de absorción molar
  unit: L/(mol cm)
c:
  symbol: "*c*"
  description: Concentración del pigmento
  unit: mol/L
l:
  symbol: "*l*"
  description: Longitud del camino a través de la muestra
  unit: cm
:::

# Abreviaturas y símbolos {chapter="Preliminares"}

## Abreviaturas

:::glossary{list=abbreviations}

## Símbolos

:::glossary{list=symbols}

# Material y métodos {chapter="Capítulo 3"}

Las hojas de las plantas de sombra tienen más :gls{chlorophyll} por unidad de superficie que las de las plantas que crecen a pleno sol. Este capítulo explica cómo se midió esa diferencia: cómo se cultivaron las plantas, cómo se extrajo el pigmento de cada hoja y cómo se leyó y comparó su :gls{absorbance}.

## Cultivo de las plantas

Se criaron cuarenta plantas de judía a partir de semilla bajo :glspl{led} en dos cámaras. Una cámara daba 600 µmol/(m² s) de :gls{par}, alrededor de un tercio del sol de pleno verano; la otra daba 120 µmol/(m² s), la luz que hay bajo un seto. Las lámparas no emitían :gls{uv}, de modo que la única diferencia entre las cámaras era la cantidad de luz. En ambas se usaron :glspl{led} de la misma marca y antigüedad, y las plantas se giraban cada dos días.

## Extracción del pigmento

A las cuatro semanas se cortó un disco de 1 cm² de la tercera hoja de cada planta y se trituró en acetona al 80 %. El extracto se centrifugó para que se asentaran los restos, y el líquido claro se vertió en una :gls{cuvette} con un camino :gls{l} de 1 cm. Todos los pasos se hicieron con una luz verde tenue, que la :gls{chlorophyll} refleja en lugar de absorber, para que el pigmento no se degradara mientras se manipulaba.

## Medida de la absorbancia

Un :gls{spectrophotometer} leyó la :gls{absorbance} :gls{A} de cada extracto a :gls{lambda} = 663 nm y 645 nm, los dos picos del pigmento en acetona. La :gls{beer-lambert}, :gls{A} = :gls{epsilon} :gls{c} :gls{l}, convierte cada lectura en una concentración :gls{c}, ya que :gls{epsilon} se conoce para cada longitud de onda y :gls{l} lo fija la :gls{cuvette}. Cada extracto se leyó tres veces y se conservó la media.

## Estadística

Las concentraciones de los dos grupos se compararon con un :gls{anova} de una vía, y la diferencia se dio por real cuando *p* < 0,05. Un segundo :gls{anova} comprobó si la hoja de la que procedía el disco influía en algo; no influía.

# Glosario {chapter="Apéndices"}

:::glossary{list=main}
