---
title: "Morning temperature and the first foraging flights of bumblebees on an upland meadow"
article:
  type: "research-article"
  shortTitle: "Bumblebee flights and morning temperature"
  journal:
    title: "Journal of Upland Field Ecology"
    abbrev: "J Upland Field Ecol"
    issn: { print: "2754-9119", electronic: "2754-9127" }
    publisher: "Moorside Scientific Press"
    ids: { publisher-id: "jufe" }
  volume: "9"
  issue: "2"
  fpage: "77"
  lpage: "79"
  doi: "10.5555/jufe.2026.0077"
  dates: { received: "2026-01-19", revised: "2026-03-09", accepted: "2026-03-30", published: "2026-04-22" }
  license: { type: "CC-BY-4.0", statement: "Open access under the Creative Commons Attribution 4.0 International licence (CC BY 4.0)." }
  copyright: { holder: "The Authors", year: "2026" }
  keywords: ["bumblebees", "foraging onset", "air temperature", "upland meadow", "logistic regression"]
  subjects: ["Research Article"]
  funding:
    - { funder: "Upland Ecology Trust", award: "UET-2025-014", recipients: "1" }
  authors:
    - { name: "Marwood, Elin", orcid: "0000-0002-1825-0097", affiliations: "fell", corresponding: "true", email: "elin.marwood@example.org", roles: "conceptualization, methodology, writing-original-draft" }
    - { name: "Okonjo, Tobias", affiliations: "fell, coast", roles: "investigation, data-curation, formal-analysis" }
    - { name: "Halloran, Siobhán", affiliations: "coast", roles: "supervision, writing-review-editing, funding-acquisition" }
  affiliations:
    - { id: "fell", department: "School of Biological Sciences", institution: "University of Fellhead", city: "Fellhead", country: "GB" }
    - { id: "coast", institution: "Coastal Pollinator Laboratory", city: "Galway", country: "IE" }
---

# Morning temperature and the first foraging flights of bumblebees on an upland meadow

:::abstract{title="Abstract"}
:::paragraphs{style="abstract"}
Bumblebees can fly in air too cold for most bees because they warm their flight muscles before take-off, but on an upland meadow the first hour of light is often colder than any threshold measured in the laboratory. We walked 24 transects every half hour from 05:30 to 08:30 on 18 summer mornings and counted bumblebees on flowers alongside shaded air temperature. The proportion of occupied transects rose along a logistic curve of temperature, reaching half at 9.4 °C. Below 7 °C bees were almost absent, regardless of light level. The onset of foraging on this meadow is set by temperature, not by dawn.
:::
:::

## Introduction {#sec-intro sec-type=intro}

A bumblebee shivers before it flies. By contracting its flight muscles against each other it can raise the temperature of its thorax to about 30 °C in air close to freezing, allowing it to forage on mornings when honeybees stay in the hive [@heinrich1979]. Warming costs nectar, however, and a bee that leaves the nest too early spends more energy than the flowers return. Field studies in lowland gardens found that bumblebees outnumber other bees most clearly in the coolest hours [@corbet1993].

Upland meadows are colder still. On a clear summer night the air near the ground can fall to a few degrees above zero, and the flowers open long before it warms. If the bees wait for warmth rather than light, the first flowers of the day receive few pollinators, and a warming climate would shift the onset of foraging earlier with each degree.

We asked at what air temperature bumblebees begin to forage on an upland hay meadow, and whether light level adds anything once air temperature is accounted for.

## Methods {#sec-methods sec-type=methods}

### Site and transects

The study meadow lies at 410 m on a north-facing slope above Fellhead and is cut for hay in late July. We marked 24 transects of 50 m, spaced at least 20 m apart, across the flowering sward of red clover, bird’s-foot trefoil and knapweed.

### Counts

On 18 mornings between 9 June and 11 July 2025, two observers walked every transect at a steady pace once each half hour from 05:30 to 08:30 and counted the bumblebees on flowers within one metre of the line. A shaded logger at 1 m recorded air temperature at each walk, and an adjacent sensor recorded irradiance. Bees were identified to species where possible; *Bombus pascuorum*, *B. lapidarius* and *B. pratorum* made up 91 % of the records [@goulson2010].

### Analysis

For each walk we scored a transect as occupied if it held at least one bee, and modelled the probability $p$ that a transect was occupied as a logistic function of air temperature $T$:

$$
p(T) = \frac{1}{1 + e^{-(\beta_0 + \beta_1 T)}} \label{eq:logistic}
$$

Setting $p = 0.5$ in \eqref{eq:logistic} gives the temperature at which half the transects are occupied:

$$
T_{50} = -\frac{\beta_0}{\beta_1} \label{eq:onset}
$$

The model was fitted by maximum likelihood with morning as a random effect, and irradiance was added as a second term to test whether it explained anything beyond temperature.

## Results {#sec-results sec-type=results}

We recorded 1,846 bees on 3,024 transect walks. Mean counts rose sharply between 06:00 and 07:30, as the air warmed by about 4 °C (:ref{id="tbl-counts"}).

::resource{id="tbl-counts"}

The logistic model gave $\beta_0 = -8.08$ and $\beta_1 = 0.86$ per °C, so that by \eqref{eq:onset} half of the transects were occupied at $T_{50} = 9.4$ °C (95 % confidence interval 8.9 to 9.9 °C). Below 7 °C fewer than one transect in ten held a bee. Adding irradiance did not improve the model (likelihood ratio test, $\chi^2 = 1.2$, $P = 0.27$): on cloudy mornings the bees came out late, but no later than temperature alone predicted.

## Discussion {#sec-discussion sec-type=discussion}

On this meadow the start of foraging followed air temperature, and irradiance added nothing once temperature was known. The threshold of about 9 °C lies within the range at which bumblebees in lowland gardens were seen to outnumber other bees [@corbet1993], which indicates that the energetic cost of warming, rather than the brightness of the morning, decides when a bee leaves the nest.

Two limitations apply. Air temperature was logged in the shade at a single height, whereas foraging bees warm faster in direct sunlight, so the effective threshold on sunlit flowers may sit below our estimate. In addition, one meadow sampled over a single summer cannot show how the threshold varies across years. Multi-slope monitoring would test whether foraging onset shifts earlier with each degree of warming, as the model predicts.

:::paragraphs{style="back"}
:::acknowledgments
We thank the farmers of Low Moss for access to the meadow and for delaying the hay cut by a week.
:::

:::data-availability
The transect counts and logger records are available from the corresponding author.
:::

:::conflict
The authors declare no competing interests.
:::
:::

## References

:::bibliography

:::references{format=bibtex}
@book{heinrich1979,
  author = {Heinrich, Bernd},
  title = {Bumblebee Economics},
  publisher = {Harvard University Press},
  address = {Cambridge, MA},
  year = 1979}
@article{corbet1993,
  author = {Corbet, Sarah A. and Fussell, M. and Ake, R. and Fraser, A. and Gunson, C. and Savage, A. and Smith, K.},
  title = {Temperature and the pollinating activity of social bees},
  journal = {Ecological Entomology}, year = 1993, volume = 18, number = 1, pages = {17--30},
  doi = {10.1111/j.1365-2311.1993.tb01075.x}}
@book{goulson2010,
  author = {Goulson, Dave},
  title = {Bumblebees: Behaviour, Ecology, and Conservation},
  edition = {2},
  publisher = {Oxford University Press},
  address = {Oxford},
  year = 2010}
:::
