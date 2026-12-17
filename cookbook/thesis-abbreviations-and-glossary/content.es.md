:::terms
anova:
  short: ANOVA
  long: análisis de la varianza
led:
  short: LED
  long: diodo emisor de luz
  shortPlural: LED
  longPlural: diodos emisores de luz
par:
  short: PAR
  long: radiación fotosintéticamente activa
  description: Radiación solar o artificial entre 400 y 700 nm que impulsa la asimilación de carbono.
ppfd:
  short: PPFD
  long: densidad de flujo de fotones fotosintéticos
  description: Flujo de fotones PAR que incide por superficie foliar y tiempo, en µmol/(m² s).
rcbd:
  short: DBCA
  long: diseño de bloques completos al azar
sla:
  short: AFE
  long: área foliar específica
  description: Cociente entre la superficie foliar fresca y su masa seca en estufa, indicador del gasto estructural.
uv:
  short: UV
  long: ultravioleta
absorbance:
  term: absorbancia
  description: Logaritmo decimal del cociente entre la luz incidente y la transmitida a una longitud de onda dada.
  seeAlso: beer-lambert
acclimation:
  term: aclimatación
  description: Ajuste fisiológico y anatómico reversible de una planta individual ante cambios sostenidos en su ambiente de cultivo.
beer-lambert:
  term: ley de Beer-Lambert
  sort: Beer-Lambert, ley de
  description: Relación lineal entre la absorbancia óptica, el coeficiente de absorción molar, la concentración y el paso óptico.
carotenoids:
  term: carotenoides
  description: Pigmentos accesorios amarillo-anaranjados que captan luz azul y disipan energía en exceso bajo alta irradiancia.
  seeAlso: chlorophyll
chlorophyll:
  term: clorofila
  description: Pigmentos verdes principales (clorofilas *a* y *b*) en membranas tilacoidales que absorben luz roja y azul.
cuvette:
  term: cubeta
  description: Celda óptica de cuarzo o borosilicato de anchura interna fija que sostiene el extracto en el espectrofotómetro.
irradiance:
  term: irradiancia
  description: Flujo radiante o fotónico incidente sobre una superficie plana por unidad de área en una banda espectral definida.
spectrophotometer:
  term: espectrofotómetro
  description: Instrumento óptico de doble haz que mide la atenuación monocromática a través de una muestra líquida.
  see: absorbance
thylakoid:
  term: tilacoide
  description: Sistema interno de membranas del cloroplasto que aloja los complejos antena colectores de luz y los centros de reacción.
lambda:
  symbol: "*λ*"
  sort: lambda
  description: Longitud de onda
  unit: nm
A:
  symbol: "*A*"
  description: Absorbancia
  unit: adimensional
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
  description: Longitud del paso óptico en la muestra
  unit: cm
n:
  symbol: "*n*"
  description: Número de réplicas por tratamiento
  unit: plantas
p:
  symbol: "*p*"
  description: Probabilidad de significación observada
  unit: adimensional
:::

# Abreviaturas y símbolos {chapter="Preliminares" subtitle="Nomenclatura y magnitudes físicas"}

## Abreviaturas

:::glossary{list=abbreviations}

## Símbolos

:::glossary{list=symbols}

# Material y métodos {chapter="Capítulo 3" subtitle="Aclimatación lumínica y reparto de pigmentos foliares"}

El follaje criado en sombra invierte más :gls{chlorophyll} por unidad de masa foliar que las hojas expandidas a pleno sol. Este capítulo describe el ensayo controlado que cuantificó la :gls{acclimation} foliar en judía de mata baja (*Phaseolus vulgaris* L. cv. Contender): regímenes lumínicos, muestreo y extracción en acetona, ensayo espectrofotométrico y análisis estadístico.

## Cultivo y regímenes lumínicos

Se germinaron cuarenta semillas uniformes en papel húmedo y se trasplantaron a macetas de 1,5 L con sustrato 3:1 de turba y perlita con abono de liberación lenta. Las plántulas se repartieron por igual (:gls{n} = 20 por régimen) entre dos cámaras dispuestas en un :gls{rcbd} con cuatro bloques por mesa. Cada cámara se iluminó solo con :glspl{led} blancos de banda estrecha a 600 µmol/(m² s) de :gls{par} —cielo abierto de mediodía— o a 120 µmol/(m² s), la sombra bajo un seto. La :gls{ppfd} del dosel se midió cada semana en nueve puntos con un sensor cuántico, manteniendo la :gls{irradiance} en ±4 %.

:Glspl{led} sin emisión :gls{uv} por debajo de 390 nm aislaron el flujo fotónico de las señales fotomorfogénicas del :gls{uv}. Ambas cámaras mantuvieron fotoperiodo de 16 h, 22 °C / 18 °C día/noche y 65 % de humedad relativa. Las macetas recibieron solución de Hoagland al 50 % cada 48 h y se rotaron en cada bloque del :gls{rcbd} cada dos días.

## Muestreo foliar y extracción de pigmentos

A los veintiocho días de la emergencia, con la tercera hoja trifoliada expandida, el muestreo comenzó dos horas tras el amanecer. Los foliolos laterales se escanearon y se secaron a 70 °C durante 48 h para calcular el :gls{sla}, que refleja el adelgazamiento laminar bajo baja :gls{ppfd}. Del foliolo central se cortaron dos discos de 1,0 cm² lejos de los nervios principales y se pesaron a 0,1 mg.

Cada par de discos se homogeneizó en mortero frío con 5 mL de acetona al 80 % tamponada con 10 mg de carbonato cálcico. Al romperse el :gls{thylakoid} se liberan :gls{chlorophyll} y :gls{carotenoids} en disolución. Los extractos se centrifugaron a 4.000 × *g* durante 10 min a 4 °C y se enrasaron a 10 mL bajo luz verde tenue —que la :gls{chlorophyll} refleja— antes de pasar a una :gls{cuvette} de cuarzo de paso :gls{l} = 1,0 cm.

## Determinación espectrofotométrica

La :gls{absorbance} óptica :gls{A} se leyó en un :gls{spectrophotometer} de doble haz ajustado a cero con acetona al 80 % en una :gls{cuvette} gemela. Las lecturas se tomaron a :gls{lambda} = 663 nm y 645 nm —los máximos rojos Q de las clorofilas *a* y *b*—, más 470 nm para :gls{carotenoids} totales y 750 nm para descartar turbidez. Todo extracto con :gls{A} > 0,85 a 663 nm se diluyó a la mitad para permanecer en el tramo lineal de la :gls{beer-lambert}.

Como la :gls{beer-lambert} vincula atenuación y molaridad mediante :gls{A} = :gls{epsilon} :gls{c} :gls{l}, cada par de lecturas da la concentración :gls{c} al introducir :gls{epsilon} y el paso :gls{l} en las ecuaciones de Arnon. Cada muestra se leyó por triplicado en 20 min y la media se expresó por área foliar (mg/m²) y masa seca mediante el :gls{sla}.

## Análisis estadístico

Los efectos sobre pigmentos totales, clorofila *a*:*b*, carotenoides/clorofila y :gls{sla} se evaluaron con un :gls{anova} de una vía tras pruebas de Shapiro-Wilk y Levene. Las diferencias entre alta y baja :gls{par} se aceptaron con :gls{p} < 0,05 (:gls{n} = 20 por cámara). Un segundo :gls{anova} mixto confirmó que el bloque y la posición explicaban menos del 3 % de la varianza residual (:gls{p} = 0,41).

# Glosario {chapter="Apéndices" subtitle="Selección de términos botánicos y ópticos"}

:::glossary{list=main}

:::callout{type="colophon"}
Compuesto en Source Serif 4 y Source Sans 3 (SIL OFL 1.1) · Texto original (CC BY 4.0)
:::
