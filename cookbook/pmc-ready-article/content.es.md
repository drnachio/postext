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
**Introducción.** La gentamicina en dosis única diaria se administra cada 24 horas a la mayoría de los adultos, pero los pacientes con función renal reducida la eliminan más despacio y requieren intervalos más amplios para evitar su acumulación.

**Métodos.** Simulamos las concentraciones séricas de 500 adultos virtuales con aclaramientos de creatinina de 20 a 120 mL/min mediante un modelo monocompartimental cuya constante de eliminación aumenta linealmente con el aclaramiento, y calculamos el intervalo que permite descender un pico de 20 mg/L por debajo de 1 mg/L antes de la dosis siguiente.

**Resultados.** El intervalo calculado fue de 24 horas o menos hasta un aclaramiento de 49 mL/min, se redondeó a 36 horas entre 31 y 48 mL/min y a 48 horas entre 23 y 30 mL/min. Por debajo de 23 mL/min ninguna pauta fija mantuvo el valle bajo 1 mg/L.

**Conclusiones.** Una tabla hospitalaria de tres intervalos reproduce bien el modelo farmacocinético por encima de 23 mL/min; por debajo de ese umbral sigue siendo imprescindible medir niveles séricos.
:::
:::

## Introducción {#sec-intro sec-type=intro}

Los aminoglucósidos ejercen una actividad bactericida dependiente de la concentración, y el cociente entre el pico sérico y la concentración mínima inhibitoria predice la respuesta clínica[@moore1987]. Su nefrotoxicidad y ototoxicidad dependen, en cambio, del tiempo durante el cual el valle permanece elevado entre dosis. Concentrar la dosis diaria en una sola infusión y aguardar a que descienda el nivel sérico atiende ambos objetivos; un programa de intervalo ampliado en 2184 adultos registró una baja incidencia de nefrotoxicidad[@nicolau1995].

Como la gentamicina se elimina casi por completo mediante filtración glomerular, la espera varía de forma inversa con la función renal: un paciente con la mitad del aclaramiento normal retiene el fármaco el doble de tiempo. Por ello los protocolos hospitalarios estiman la función renal a pie de cama y espacian la pauta según franjas discretas. Analizamos cómo un único modelo lineal de eliminación se traduce en los intervalos de un protocolo de planta y dónde dejan de servir las pautas fijas.

## Métodos {#sec-methods sec-type=methods}

Esta simulación se ha diseñado para el Recetario de Postext con parámetros farmacocinéticos ilustrativos y pacientes virtuales; sus resultados no constituyen una pauta clínica de dosificación.

### Función renal

El aclaramiento de creatinina $\mathrm{ClCr}$, en mL/min, se estimó a partir de la edad, el peso corporal $W$ en kg y la creatinina sérica $S_{\mathrm{Cr}}$ en mg/dL mediante la ecuación de Cockcroft-Gault[@cockcroft1976], multiplicada por 0,85 en mujeres:

$$
\mathrm{ClCr} = \frac{(140 - \mathrm{edad}) \, W}{72 \, S_{\mathrm{Cr}}} \label{eq:cg}
$$

### Modelo farmacocinético

La constante de eliminación de primer orden $k_e$, en h^−1^, se modeló como función lineal del aclaramiento de creatinina:

$$
k_e = 0{,}0024 \, \mathrm{ClCr} + 0{,}01 \label{eq:ke}
$$

Tras una infusión intravenosa de 30 minutos que alcanza un pico $C_{\max}$, la concentración sérica desciende de forma monoexponencial como en un solo compartimento[@sawchuk1976]:

$$
C(t) = C_{\max} \, e^{-k_e t} \label{eq:decay}
$$

Al despejar en \eqref{eq:decay} el tiempo necesario para alcanzar el valle objetivo $C_{\min}$ y sumar la duración de la infusión $t_{\mathrm{inf}} = 0{,}5\text{ h}$, se obtiene el intervalo mínimo de dosis:

$$
\tau = \frac{\ln(C_{\max} / C_{\min})}{k_e} + t_{\mathrm{inf}} \label{eq:tau}
$$

### Simulación

Generamos 500 adultos virtuales de 18 a 90 años, repartidos por igual según sexo, con pesos y creatininas que abarcaron aclaramientos de 20 a 120 mL/min por \eqref{eq:cg}. Para cada sujeto calculamos $k_e$ con \eqref{eq:ke}, la semivida $t_{1/2} = \ln 2 / k_e$ y $\tau$ con \eqref{eq:tau}, tomando $C_{\max} = 20$ mg/L y $C_{\min} = 1$ mg/L, y redondeando $\tau$ hacia arriba a 24, 36 o 48 horas.

## Resultados {#sec-results sec-type=results}

La semivida creció más de cinco veces en el rango simulado, de 2,3 horas con 120 mL/min a 12,0 horas con 20 mL/min, llevando el intervalo mínimo de 10,6 a 52,2 horas (:ref{id="tbl-intervals"}). Todos los pacientes con un aclaramiento de 49 mL/min o mayor bajaron de 1 mg/L antes de las 24 horas. Entre 31 y 48 mL/min el intervalo se redondeó a 36 horas y entre 23 y 30 mL/min a 48 horas. Por debajo de 23 mL/min, $\tau$ superó las 48 horas y ninguna pauta fija mantuvo el valle bajo 1 mg/L.

::resource{id="tbl-intervals"}

Las curvas de concentración frente al tiempo (:ref{id="fig-decay"}) muestran por qué las franjas se estrechan con rapidez cuando cae el aclaramiento. Con 100 y 60 mL/min el descenso cruza el umbral de 1 mg/L mucho antes de las 24 horas. Con 40 y 30 mL/min las trayectorias se aplanan dentro de las ventanas de 24–36 y 36–48 horas, mientras que con 20 mL/min el nivel sérico permanece en 1,24 mg/L incluso a las 48 horas.

::resource{id="fig-decay"}

## Discusión {#sec-discussion sec-type=discussion}

Una sola relación lineal entre aclaramiento renal y eliminación reproduce las tres franjas de dosificación —cada 24, 36 o 48 horas— habituales en protocolos hospitalarios, y delimita el umbral por debajo del cual las pautas fijas dejan de evitar la acumulación en el valle. Las franjas son amplias con función renal conservada y se comprimen por debajo de 40 mL/min porque \eqref{eq:tau} es inversamente proporcional a $k_e$: reducir la eliminación a la mitad duplica el tiempo de lavado, de modo que pequeños errores al estimar el aclaramiento producen grandes variaciones del intervalo.

De la estructura del modelo se derivan dos limitaciones clínicas. Primero, la cinética monocompartimental omite la variación interindividual del volumen de distribución, que aumenta en sepsis, edemas o quemaduras y modifica el pico inicial. Segundo, la ecuación de Cockcroft-Gault pierde precisión en fracaso renal inestable, pesos extremos y adultos mayores con poca masa muscular, precisamente los pacientes cercanos al corte de 23 mL/min. En ellos las tablas fijas deben ceder paso a la monitorización de niveles séricos y la redosificación individualizada.

:::paragraphs{style="back"}
:::acknowledgments
Agradecemos a los residentes de farmacia clínica del Riverside University Hospital que cotejaran las franjas del protocolo hospitalario con los resultados de la simulación.
:::

:::data-availability
El código de la simulación y los 500 registros virtuales están disponibles a petición razonada a la autora de correspondencia.
:::

:::conflict
Los autores declaran no tener conflictos de intereses.
:::
:::

## Referencias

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
