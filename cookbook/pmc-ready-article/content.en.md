---
title: "Dosing intervals for once-daily gentamicin from creatinine clearance: a simulation study"
article:
  type: "research-article"
  shortTitle: "Gentamicin intervals from creatinine clearance"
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
  license: { type: "CC-BY-4.0", statement: "This article is distributed under the terms of the Creative Commons Attribution 4.0 International License." }
  copyright: { holder: "The Authors", year: "2026" }
  keywords: ["gentamicin", "aminoglycosides", "pharmacokinetics", "creatinine clearance", "dosing interval"]
  subjects: ["Original Research"]
  funding:
    - { funder: "Riverside Hospitals Research Fund", award: "RHRF-2025-031", recipients: "1, 3" }
  authors:
    - { name: "Varga, Lena", orcid: "0000-0002-1825-0097", affiliations: "pharm", corresponding: "true", email: "lena.varga@example.org", roles: "conceptualization, methodology, software, writing-original-draft" }
    - { name: "Adeyemi, Kofi", affiliations: "pharm", roles: "formal-analysis, validation, visualization" }
    - { name: "Lindqvist, Maja", affiliations: "pharm, neph", roles: "supervision, writing-review-editing, funding-acquisition" }
    - { name: "Castellanos, Inés", affiliations: "neph", roles: "investigation, data-curation, writing-review-editing" }
  affiliations:
    - { id: "pharm", department: "Department of Clinical Pharmacy", institution: "Riverside University Hospital", city: "Riverside", country: "GB" }
    - { id: "neph", department: "Renal Unit", institution: "Hospital Universitario del Ebro", city: "Zaragoza", country: "ES" }
---

# Dosing intervals for once-daily gentamicin from creatinine clearance: a simulation study {style="article"}

:::abstract{title="Abstract"}
:::paragraphs{style="abstract"}
**Background.** Once-daily gentamicin is given every 24 hours to most adults, but patients with reduced renal function clear it more slowly and need longer intervals.

**Methods.** We simulated the serum concentrations of 500 virtual adults with creatinine clearances from 20 to 120 mL/min, using a one-compartment model whose elimination rate rises linearly with clearance, and computed the interval that lets a peak of 20 mg/L fall below 1 mg/L before the next dose.

**Results.** The interval was 24 hours or less down to a clearance of 49 mL/min, 36 hours from 31 to 48 mL/min and 48 hours from 23 to 30 mL/min. Below 23 mL/min no fixed interval kept the trough under 1 mg/L.

**Conclusions.** A table of three intervals by clearance reproduces the model closely enough for a ward protocol, with serum levels for the patients below 23 mL/min.
:::
:::

## Introduction {#sec-intro sec-type=intro}

Aminoglycosides kill bacteria in proportion to their peak concentration, and the ratio of the peak to the minimal inhibitory concentration predicts the clinical response [@moore1987]. Their toxicity to the kidney and the ear depends instead on how long the concentration stays high between doses. Giving the whole daily dose at once, and waiting until the level has fallen before the next, serves both ends; a program that did so in 2,184 adults reported a low rate of nephrotoxicity [@nicolau1995].

The wait depends on how fast the drug is cleared, and gentamicin is cleared almost entirely by the kidney. A patient with half the normal renal function keeps the drug for twice as long. Ward protocols therefore estimate renal function at the bedside and lengthen the interval when it is low. We asked how a single model of elimination translates into the intervals such a protocol can print.

## Methods {#sec-methods sec-type=methods}

This is a simulation written for the Postext Cookbook. Its parameters are illustrative, its patients are virtual, and its results are not dosing guidance.

### Renal function

Creatinine clearance $\mathrm{CrCl}$, in mL/min, was estimated from age, weight $W$ in kg and serum creatinine $S_{\mathrm{Cr}}$ in mg/dL by the formula of Cockcroft and Gault [@cockcroft1976], multiplied by 0.85 for women:

$$
\mathrm{CrCl} = \frac{(140 - \mathrm{age}) \, W}{72 \, S_{\mathrm{Cr}}} \label{eq:cg}
$$

### Pharmacokinetic model

The elimination rate constant $k_e$, in h^−1^, was taken to rise linearly with clearance:

$$
k_e = 0.0024 \, \mathrm{CrCl} + 0.01 \label{eq:ke}
$$

After a 30-minute infusion that reaches the peak $C_{\max}$, the serum concentration falls as in a single compartment [@sawchuk1976]:

$$
C(t) = C_{\max} \, e^{-k_e t} \label{eq:decay}
$$

Solving \eqref{eq:decay} for the time at which $C$ reaches a trough $C_{\min}$, and adding the infusion time $t_{\mathrm{inf}}$, gives the dosing interval:

$$
\tau = \frac{\ln(C_{\max} / C_{\min})}{k_e} + t_{\mathrm{inf}} \label{eq:tau}
$$

### Simulation

We drew 500 virtual adults aged 18 to 90 years with weights and creatinine values that gave clearances from 20 to 120 mL/min by \eqref{eq:cg}. For each we computed $k_e$ by \eqref{eq:ke} and $\tau$ by \eqref{eq:tau} with $C_{\max} = 20$ mg/L and $C_{\min} = 1$ mg/L, and rounded $\tau$ up to 24, 36 or 48 hours.

## Results {#sec-results sec-type=results}

The computed interval fell from 52 hours at a clearance of 20 mL/min to 11 hours at 120 mL/min (:ref{id="tbl-intervals"}). All patients with a clearance of 49 mL/min or more were served by 24 hours. Between 31 and 48 mL/min the interval rounded to 36 hours, and between 23 and 30 mL/min to 48 hours. Below 23 mL/min the computed interval exceeded 48 hours, and no fixed schedule kept the trough under 1 mg/L.

::resource{id="tbl-intervals"}

## Discussion {#sec-discussion sec-type=discussion}

A single linear relation between elimination and creatinine clearance yields the three intervals that many ward protocols already print, and shows where they stop working. The bands are wide because the interval grows slowly at high clearance and quickly at low clearance, as \eqref{eq:tau} predicts: halving $k_e$ doubles the time to the trough.

The model ignores the variation in volume of distribution and the error of the Cockcroft–Gault estimate, both of which are large in the patients with the lowest clearance. Those are the patients for whom the table offers no interval, and for whom measured serum levels remain the rule.

:::paragraphs{style="back"}
:::acknowledgments
We thank the pharmacy residents of Riverside University Hospital for checking the protocol tables against the model.
:::

:::data-availability
The simulation code and the 500 virtual patients are available from the corresponding author.
:::

:::conflict
The authors declare no competing interests.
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
