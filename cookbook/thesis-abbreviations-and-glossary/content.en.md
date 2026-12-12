:::terms
uv:
  short: UV
  long: ultraviolet
par:
  short: PAR
  long: photosynthetically active radiation
  description: Light between 400 and 700 nm, the band a leaf uses to make sugar.
led:
  short: LED
  long: light-emitting diode
  shortPlural: LEDs
  longPlural: light-emitting diodes
anova:
  short: ANOVA
  long: analysis of variance
chlorophyll:
  term: chlorophyll
  description: The green pigment of a leaf, which absorbs red and blue light and reflects green.
absorbance:
  term: absorbance
  description: How much light a sample takes in at one wavelength, on a logarithmic scale.
  seeAlso: beer-lambert
beer-lambert:
  term: Beer–Lambert law
  sort: Beer-Lambert law
  description: The rule that absorbance grows in step with the concentration of a pigment and the length of the light's path.
cuvette:
  term: cuvette
  description: A small square tube of glass or plastic that holds a sample in the light beam.
spectrophotometer:
  term: spectrophotometer
  description: An instrument that measures the absorbance of a sample at each wavelength.
  see: absorbance
lambda:
  symbol: "*λ*"
  sort: lambda
  description: Wavelength
  unit: nm
A:
  symbol: "*A*"
  description: Absorbance
  unit: no unit
epsilon:
  symbol: "*ε*"
  sort: epsilon
  description: Molar absorption coefficient
  unit: L/(mol cm)
c:
  symbol: "*c*"
  description: Concentration of the pigment
  unit: mol/L
l:
  symbol: "*l*"
  description: Path length through the sample
  unit: cm
:::

# Abbreviations and symbols {chapter="Front matter"}

## Abbreviations

:::glossary{list=abbreviations}

## Symbols

:::glossary{list=symbols}

# Materials and methods {chapter="Chapter 3"}

The leaves of shade plants hold more :gls{chlorophyll} for their area than the leaves of plants grown in full sun. This chapter sets out how that difference was measured: how the plants were grown, how the pigment was taken out of each leaf, and how its :gls{absorbance} was read and compared.

## Growing the plants

Forty bean plants were raised from seed under :glspl{led} in two cabinets. One cabinet gave 600 µmol/(m² s) of :gls{par}, about a third of full summer sun; the other gave 120 µmol/(m² s), the light under a hedge. The lamps gave no :gls{uv}, so that the only difference between the cabinets was the amount of light. :Glspl{led} of the same make and age were used in both, and the plants were turned every two days.

## Extracting the pigment

After four weeks, one disc of 1 cm² was cut from the third leaf of each plant and ground in 80 % acetone. The extract was spun to settle the debris, and the clear liquid was poured into a :gls{cuvette} with a path :gls{l} of 1 cm. Every step took place under dim green light, which :gls{chlorophyll} reflects rather than absorbs, so the pigment did not fade while it was handled.

## Measuring absorbance

A :gls{spectrophotometer} read the :gls{absorbance} :gls{A} of each extract at :gls{lambda} = 663 nm and 645 nm, the two peaks of the pigment in acetone. The :gls{beer-lambert}, :gls{A} = :gls{epsilon} :gls{c} :gls{l}, turns each reading into a concentration :gls{c}, since :gls{epsilon} is known for each wavelength and :gls{l} is fixed by the :gls{cuvette}. Each extract was read three times and the mean kept.

## Statistics

The concentrations of the two groups were compared with a one-way :gls{anova}, and the difference was taken as real when *p* < 0.05. A second :gls{anova} tested whether the leaf the disc came from made any difference; it did not.

# Glossary {chapter="Back matter"}

:::glossary{list=main}
