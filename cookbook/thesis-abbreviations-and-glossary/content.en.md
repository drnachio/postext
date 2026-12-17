:::terms
anova:
  short: ANOVA
  long: analysis of variance
led:
  short: LED
  long: light-emitting diode
  shortPlural: LEDs
  longPlural: light-emitting diodes
par:
  short: PAR
  long: photosynthetically active radiation
  description: Solar or artificial radiation between 400 and 700 nm used to drive carbon assimilation.
ppfd:
  short: PPFD
  long: photosynthetic photon flux density
  description: Flux of PAR photons incident per unit leaf area and time, in µmol/(m² s).
rcbd:
  short: RCBD
  long: randomised complete block design
sla:
  short: SLA
  long: specific leaf area
  description: Ratio of fresh leaf lamina area to oven-dry mass, reflecting investment in structural tissue.
uv:
  short: UV
  long: ultraviolet
absorbance:
  term: absorbance
  description: Base-ten logarithm of the ratio of incident to transmitted light intensity at one wavelength.
  seeAlso: beer-lambert
acclimation:
  term: acclimation
  description: Reversible physiological and anatomical adjustment of an individual plant to sustained changes in its growth environment.
beer-lambert:
  term: Beer–Lambert law
  sort: Beer-Lambert law
  description: Linear relation linking optical absorbance to molar absorption coefficient, concentration, and optical path length.
carotenoids:
  term: carotenoids
  description: Accessory yellow-orange pigments that harvest blue light and quench triplet chlorophyll under excess irradiance.
  seeAlso: chlorophyll
chlorophyll:
  term: chlorophyll
  description: Primary green pigments (chlorophylls *a* and *b*) in thylakoid membranes that absorb red and blue photons.
cuvette:
  term: cuvette
  description: Optical quartz or borosilicate cell of fixed internal width holding a liquid extract in the spectrophotometer beam.
irradiance:
  term: irradiance
  description: Radiant energy or photon flux incident on a flat surface per unit area within a defined spectral waveband.
spectrophotometer:
  term: spectrophotometer
  description: Dual-beam optical instrument that measures monochromatic attenuation across a liquid sample.
  see: absorbance
thylakoid:
  term: thylakoid
  description: Internal chloroplast membrane network housing light-harvesting antenna complexes and reaction centres.
lambda:
  symbol: "*λ*"
  sort: lambda
  description: Wavelength
  unit: nm
A:
  symbol: "*A*"
  description: Absorbance
  unit: dimensionless
epsilon:
  symbol: "*ε*"
  sort: epsilon
  description: Molar absorption coefficient
  unit: L/(mol cm)
c:
  symbol: "*c*"
  description: Pigment concentration
  unit: mol/L
l:
  symbol: "*l*"
  description: Optical path length through the sample
  unit: cm
n:
  symbol: "*n*"
  description: Replicate count per treatment
  unit: plants
p:
  symbol: "*p*"
  description: Observed significance probability
  unit: dimensionless
:::

# Abbreviations and symbols {chapter="Front matter" subtitle="Nomenclature and physical quantities"}

## Abbreviations

:::glossary{list=abbreviations}

## Symbols

:::glossary{list=symbols}

# Materials and methods {chapter="Chapter 3" subtitle="Light acclimation and foliar pigment partitioning"}

Shade-grown foliage invests more :gls{chlorophyll} per unit leaf mass than leaves expanding in full sun. This chapter sets out the controlled experiment used to quantify foliar :gls{acclimation} in bush bean (*Phaseolus vulgaris* L. cv. Contender): the light regimes, leaf sampling and acetone extraction, spectrophotometric assay, and statistical analysis.

## Plant cultivation and light regimes

Forty uniform seeds were germinated on moist filter paper and transplanted into 1.5 L pots of 3:1 peat–perlite mix with slow-release fertiliser. Seedlings were divided equally (:gls{n} = 20 per regime) across two walk-in cabinets laid out as a :gls{rcbd} of four blocks. Each cabinet used narrow-band white :glspl{led} delivering either 600 µmol/(m² s) of :gls{par}—matching open midday sky—or 120 µmol/(m² s), typical of hedge shade. Canopy :gls{ppfd} was checked weekly at nine grid points with a quantum sensor, holding target :gls{irradiance} within ±4 %.

:Glspl{led} emitted no :gls{uv} below 390 nm, isolating photon flux from photomorphogenic :gls{uv} cues. Both cabinets held a 16 h photoperiod, 22 °C / 18 °C day/night temperatures, and 65 % relative humidity. Pots received half-strength Hoagland solution every 48 h and were rotated within each :gls{rcbd} block every two days.

## Leaf sampling and pigment extraction

Twenty-eight days after emergence, when the third trifoliate leaf was fully expanded, sampling began two hours after dawn. Lateral leaflets were scanned for area and oven-dried at 70 °C for 48 h to measure :gls{sla}, tracking laminar thinning under low :gls{ppfd}. From the central leaflet of each plant, two 1.0 cm² discs were punched clear of main veins and weighed to 0.1 mg.

Each disc pair was ground in a chilled mortar with 5 mL of cold 80 % aqueous acetone buffered with 10 mg of calcium carbonate against phaeophytin formation. Disrupting the :gls{thylakoid} membranes releases :gls{chlorophyll} and :gls{carotenoids} into the solvent. Homogenates were spun at 4,000 × *g* for 10 min at 4 °C and brought to 10 mL under dim green safelight—which :gls{chlorophyll} reflects—before entering a quartz :gls{cuvette} of path :gls{l} = 1.0 cm.

## Spectrophotometric determination

Optical :gls{absorbance} :gls{A} was read on a dual-beam :gls{spectrophotometer} zeroed against an 80 % acetone blank in a matched :gls{cuvette}. Readings were recorded at :gls{lambda} = 663 nm and 645 nm—the red Q-band peaks of chlorophylls *a* and *b*—plus 470 nm for total :gls{carotenoids} and 750 nm to check turbidity. Any extract with :gls{A} > 0.85 at 663 nm was diluted twofold so every reading stayed inside the linear range of the :gls{beer-lambert}.

Because the :gls{beer-lambert} links attenuation to molarity via :gls{A} = :gls{epsilon} :gls{c} :gls{l}, each reading pair gives concentration :gls{c} once published values of :gls{epsilon} and path :gls{l} enter Arnon's equations. Extracts were scanned three times within 20 min, and the mean was expressed per leaf area (mg/m²) and dry mass via paired :gls{sla} values.

## Statistical analysis

Treatment effects on total pigments, the chlorophyll *a*:*b* ratio, carotenoid share, and :gls{sla} were tested by one-way :gls{anova} after Shapiro–Wilk and Levene checks. Differences between high- and low-:gls{par} cabinets were accepted at :gls{p} < 0.05 (:gls{n} = 20 per regime). A second mixed-model :gls{anova} confirmed that bench block and leaflet position explained under 3 % of residual variance (:gls{p} = 0.41).

# Glossary {chapter="Back matter" subtitle="Selected botanical and optical terms"}

:::glossary{list=main}

:::callout{type="colophon"}
Set in Source Serif 4 and Source Sans 3 (SIL OFL 1.1) · Original text (CC BY 4.0)
:::
