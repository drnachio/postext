---
title: Leaf wetness and spore release in a terraced olive grove
article:
  type: research-article
  shortTitle: Leaf wetness and spore release
  journal:
    title: Journal of Mediterranean Field Ecology
    abbrev: J Mediterr Field Ecol
    issn: { print: 2049-3630, electronic: 1932-6203 }
    publisher: Example Field Press
    ids: { publisher-id: jmfe }
  volume: 12
  issue: 3
  fpage: 181
  lpage: 190
  doi: 10.5555/jmfe.2026.0181
  dates: { received: 2026-01-14, revised: 2026-03-02, accepted: 2026-03-20, published: 2026-04-08 }
  license: { type: CC-BY-4.0 }
  copyright: { holder: The Authors, year: 2026 }
  keywords: [leaf wetness, spore dispersal, olive, microclimate]
  subjects: [Research Article]
  funding:
    - { funder: Agencia Estatal de Investigación, funderId: 10.13039/501100011033, award: PID2023-0001, recipients: [1] }
  authors:
    - name: { given: Ana, family: Ruiz }
      orcid: 0000-0002-1825-0097
      affiliations: [a1]
      corresponding: true
      email: ana.ruiz@example.org
      roles: [conceptualization, methodology, writing-original-draft]
    - name: { given: Luis, family: Pérez }
      orcid: 0000-0001-5109-3700
      affiliations: [a1, a2]
      roles: [investigation, data-curation, formal-analysis]
    - name: { given: Marta, family: Gil }
      orcid: 0000-0002-1694-233X
      affiliations: [a2]
      roles: [supervision, writing-review-editing, funding-acquisition]
  affiliations:
    - { id: a1, department: Department of Plant Biology, institution: Institute of Agroecology, city: Granada, country: ES, ror: https://ror.org/05xmpl123 }
    - { id: a2, institution: Coastal Climate Laboratory, city: Lisbon, country: PT }
  translations:
    es: { title: Humectación foliar y liberación de esporas en un olivar en terrazas }
---

# Leaf wetness and spore release in a terraced olive grove

:::abstract
Leaf wetness controls when fungal spores leave their lesions. We logged wetness, temperature and airborne spores on three terraces for two seasons and found that release follows the drying front, not the onset of wetness.
:::

## Introduction {#sec-intro sec-type=intro}

Olive leaf spot spreads in wet weeks [@obanor2008; @viruega2011]. Wetness is usually summarised as its duration $D$ in hours, the quantity most infection models read.[^models] Here we ask *when*, within a wet spell, spores are released.

[^models]: Duration models fit infection well but say nothing of the hour of release.

## Methods {#sec-methods sec-type=methods}

Sensors on each terrace logged leaf wetness every ten minutes (:ref{id="fig-sensors"}). Spore counts were fitted to the drying rate $r$ as

$$
N(t) = N_0 \, e^{-r t} \label{eq:decay}
$$

where $N_0$ is the count at the end of the wet spell; \eqref{eq:decay} has one free parameter.

::resource{id="fig-sensors"}

### Sites

The three terraces face south and differ in height by **40 m** in all.

- Lower terrace, by the stream
- Middle terrace
  - with a windbreak
- Upper terrace

## Results {#sec-results sec-type=results}

Counts peaked as leaves dried (:ref{id="tbl-counts"}), with a mean lag of 1.4 h; see also equation :ref{id="eq:decay"} and [the methods](#sec-methods).

::resource{id="tbl-counts"}

> Release follows the drying front.

## Discussion {#sec-discussion sec-type=discussion}

Models that count wet hours alone miss the timing that matters for spraying [@viruega2011].

:::acknowledgments
We thank the growers of the cooperative for access to their terraces.
:::

:::data-availability
The sensor logs are available from the corresponding author.
:::

:::conflict
The authors declare no competing interests.
:::

:::supplementary{href="supplement-s1.csv" title="Table S1"}
Hourly sensor readings for both seasons.
:::

:::references
@article{obanor2008,
  author = {Obanor, Florence O. and Walter, Monika and Jones, E. Eirian},
  title = {Effects of temperature, relative humidity, leaf wetness and leaf age on infection},
  journal = {Plant Pathology},
  year = {2008},
  volume = {57},
  number = {5},
  pages = {860--868},
  doi = {10.1111/j.1365-3059.2008.01834.x}
}
@book{viruega2011,
  author = {Viruega, José R. and Moral, Juan},
  title = {Epidemiology of olive leaf spot},
  publisher = {Example Agrarian Press},
  address = {Córdoba},
  year = {2011}
}
:::
