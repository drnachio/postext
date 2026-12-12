---
title: "Intervalos de dosis de la gentamicina en dosis única diaria a partir del aclaramiento de creatinina: un estudio de simulación"
article:
  type: "research-article"
  shortTitle: "Intervalos de gentamicina según el aclaramiento"
  journal:
    title: "Annals of Bedside Pharmacology"
    abbrev: "Ann Bedside Pharmacol"
    issn: { print: "3051-7761", electronic: "3051-777X" }
    publisher: "Riverside Medical Press"
    ids: { publisher-id: "abp", nlm-ta: "Ann Bedside Pharmacol" }
  volume: "4"
  issue: "6"
  fpage: "412"
  lpage: "413"
  doi: "10.5555/abp.2026.0412"
  dates: { received: "2026-05-04", revised: "2026-07-13", accepted: "2026-08-02", published: "2026-09-15" }
  license: { type: "CC-BY-4.0", statement: "Este artículo se distribuye con la licencia Creative Commons Atribución 4.0 Internacional." }
  copyright: { holder: "Los autores", year: "2026" }
  keywords: ["gentamicina", "aminoglucósidos", "farmacocinética", "aclaramiento de creatinina", "intervalo de dosis"]
  subjects: ["Investigación original"]
  funding:
    - { funder: "Riverside Hospitals Research Fund", award: "RHRF-2025-031", recipients: "1, 3" }
  authors:
    - { name: "Varga, Lena", orcid: "0000-0002-1825-0097", affiliations: "pharm", corresponding: "true", email: "lena.varga@example.org", roles: "conceptualization, methodology, software, writing-original-draft" }
    - { name: "Adeyemi, Kofi", affiliations: "pharm", roles: "formal-analysis, validation, visualization" }
    - { name: "Lindqvist, Maja", affiliations: "pharm, neph", roles: "supervision, writing-review-editing, funding-acquisition" }
    - { name: "Castellanos, Inés", affiliations: "neph", roles: "investigation, data-curation, writing-review-editing" }
  affiliations:
    - { id: "pharm", department: "Department of Clinical Pharmacy", institution: "Riverside University Hospital", city: "Riverside", country: "GB" }
    - { id: "neph", department: "Unidad de Nefrología", institution: "Hospital Universitario del Ebro", city: "Zaragoza", country: "ES" }
---

# Intervalos de dosis de la gentamicina en dosis única diaria a partir del aclaramiento de creatinina: un estudio de simulación {style="article"}

:::abstract{title="Resumen"}
:::paragraphs{style="abstract"}
**Introducción.** La gentamicina en dosis única diaria se administra cada 24 horas a la mayoría de los adultos, pero los pacientes con la función renal reducida la eliminan más despacio y necesitan intervalos más largos.

**Métodos.** Simulamos las concentraciones séricas de 500 adultos virtuales con aclaramientos de creatinina de 20 a 120 mL/min, con un modelo de un compartimento cuya velocidad de eliminación crece linealmente con el aclaramiento, y calculamos el intervalo que deja caer un pico de 20 mg/L por debajo de 1 mg/L antes de la dosis siguiente.

**Resultados.** El intervalo fue de 24 horas o menos hasta un aclaramiento de 49 mL/min, de 36 horas entre 31 y 48 mL/min y de 48 horas entre 23 y 30 mL/min. Por debajo de 23 mL/min, ningún intervalo fijo mantuvo el valle por debajo de 1 mg/L.

**Conclusiones.** Una tabla de tres intervalos según el aclaramiento reproduce el modelo con la precisión suficiente para un protocolo de planta, con niveles séricos para los pacientes por debajo de 23 mL/min.
:::
:::

## Introducción {#sec-intro sec-type=intro}

Los aminoglucósidos matan las bacterias en proporción a su concentración máxima, y el cociente entre el pico y la concentración mínima inhibitoria predice la respuesta clínica [@moore1987]. Su toxicidad para el riñón y el oído depende, en cambio, del tiempo que la concentración se mantiene alta entre dosis. Dar toda la dosis diaria de una vez, y esperar a que el nivel baje antes de la siguiente, sirve a los dos fines; un programa que lo hizo en 2184 adultos comunicó una tasa baja de nefrotoxicidad [@nicolau1995].

La espera depende de lo deprisa que se elimina el fármaco, y la gentamicina se elimina casi por completo por el riñón. Un paciente con la mitad de la función renal normal conserva el fármaco el doble de tiempo. Por eso los protocolos de planta estiman la función renal a pie de cama y alargan el intervalo cuando es baja. Nos preguntamos cómo se traduce un único modelo de eliminación en los intervalos que puede imprimir un protocolo así.

## Métodos {#sec-methods sec-type=methods}

Esta es una simulación escrita para el Recetario de Postext. Sus parámetros son ilustrativos, sus pacientes son virtuales y sus resultados no son una pauta de dosificación.

### Función renal

El aclaramiento de creatinina $\mathrm{ClCr}$, en mL/min, se estimó a partir de la edad, el peso $W$ en kg y la creatinina sérica $S_{\mathrm{Cr}}$ en mg/dL con la fórmula de Cockcroft y Gault [@cockcroft1976], multiplicada por 0,85 en las mujeres:

$$
\mathrm{ClCr} = \frac{(140 - \mathrm{edad}) \, W}{72 \, S_{\mathrm{Cr}}} \label{eq:cg}
$$

### Modelo farmacocinético

Se supuso que la constante de eliminación $k_e$, en h^−1^, crece linealmente con el aclaramiento:

$$
k_e = 0{,}0024 \, \mathrm{ClCr} + 0{,}01 \label{eq:ke}
$$

Tras una infusión de 30 minutos que alcanza el pico $C_{\max}$, la concentración sérica cae como en un solo compartimento [@sawchuk1976]:

$$
C(t) = C_{\max} \, e^{-k_e t} \label{eq:decay}
$$

Al despejar en \eqref{eq:decay} el tiempo en que $C$ llega a un valle $C_{\min}$, y sumar el tiempo de infusión $t_{\mathrm{inf}}$, se obtiene el intervalo de dosis:

$$
\tau = \frac{\ln(C_{\max} / C_{\min})}{k_e} + t_{\mathrm{inf}} \label{eq:tau}
$$

### Simulación

Generamos 500 adultos virtuales de 18 a 90 años, con pesos y creatininas que daban aclaramientos de 20 a 120 mL/min según \eqref{eq:cg}. Para cada uno calculamos $k_e$ con \eqref{eq:ke} y $\tau$ con \eqref{eq:tau}, con $C_{\max} = 20$ mg/L y $C_{\min} = 1$ mg/L, y redondeamos $\tau$ hacia arriba a 24, 36 o 48 horas.

## Resultados {#sec-results sec-type=results}

El intervalo calculado bajó de 52 horas con un aclaramiento de 20 mL/min a 11 horas con 120 mL/min (:ref{id="tbl-intervals"}). A todos los pacientes con un aclaramiento de 49 mL/min o más les bastaban 24 horas. Entre 31 y 48 mL/min el intervalo se redondeó a 36 horas, y entre 23 y 30 mL/min a 48 horas. Por debajo de 23 mL/min el intervalo calculado superó las 48 horas, y ninguna pauta fija mantuvo el valle por debajo de 1 mg/L.

::resource{id="tbl-intervals"}

## Discusión {#sec-discussion sec-type=discussion}

Una sola relación lineal entre la eliminación y el aclaramiento de creatinina da los tres intervalos que muchos protocolos de planta ya imprimen, y muestra dónde dejan de servir. Las franjas son anchas porque el intervalo crece despacio con aclaramientos altos y deprisa con los bajos, como predice \eqref{eq:tau}: reducir $k_e$ a la mitad duplica el tiempo hasta el valle.

El modelo no tiene en cuenta la variación del volumen de distribución ni el error de la estimación de Cockcroft-Gault, que son grandes precisamente en los pacientes con el aclaramiento más bajo. Son los pacientes para los que la tabla no ofrece intervalo, y en ellos la regla sigue siendo medir los niveles séricos.

:::paragraphs{style="back"}
:::acknowledgments
Agradecemos a los residentes de farmacia del Riverside University Hospital que cotejaran las tablas del protocolo con el modelo.
:::

:::data-availability
El código de la simulación y los 500 pacientes virtuales están disponibles a petición de la autora de correspondencia.
:::

:::conflict
Los autores declaran que no tienen conflictos de intereses.
:::
:::

:::bibliography

:::references{format=bibtex}
@article{moore1987,
  author = {Moore, R. D. and Lietman, P. S. and Smith, C. R.},
  title = {Clinical response to aminoglycoside therapy: importance of the ratio of peak concentration to minimal inhibitory concentration},
  journal = {Journal of Infectious Diseases}, year = 1987, volume = 155, number = 1, pages = {93--99},
  doi = {10.1093/infdis/155.1.93}}
@article{nicolau1995,
  author = {Nicolau, D. P. and Freeman, C. D. and Belliveau, P. P. and Nightingale, C. H. and Ross, J. W. and Quintiliani, R.},
  title = {Experience with a once-daily aminoglycoside program administered to 2,184 adult patients},
  journal = {Antimicrobial Agents and Chemotherapy}, year = 1995, volume = 39, number = 3, pages = {650--655},
  doi = {10.1128/AAC.39.3.650}}
@article{cockcroft1976,
  author = {Cockcroft, D. W. and Gault, M. H.},
  title = {Prediction of creatinine clearance from serum creatinine},
  journal = {Nephron}, year = 1976, volume = 16, number = 1, pages = {31--41},
  doi = {10.1159/000180580}}
@article{sawchuk1976,
  author = {Sawchuk, R. J. and Zaske, D. E.},
  title = {Pharmacokinetics of dosing regimens which utilize multiple intravenous infusions: gentamicin in burn patients},
  journal = {Journal of Pharmacokinetics and Biopharmaceutics}, year = 1976, volume = 4, number = 2, pages = {183--195},
  doi = {10.1007/BF01086153}}
:::
