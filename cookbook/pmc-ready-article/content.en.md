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
**Background.** Once-daily gentamicin is administered every 24 hours to most adults, yet patients with reduced renal function clear the drug more slowly and require extended intervals to avoid accumulation.

**Methods.** We simulated serum concentrations in 500 virtual adults with creatinine clearances from 20 to 120 mL/min using a one-compartment model whose elimination rate increases linearly with clearance, and calculated the interval allowing a peak of 20 mg/L to decline below 1 mg/L before the next dose.

**Results.** Calculated intervals remained at 24 hours or less down to a clearance of 49 mL/min, rounded to 36 hours between 31 and 48 mL/min, and to 48 hours between 23 and 30 mL/min. Below 23 mL/min no fixed schedule maintained troughs below 1 mg/L.

**Conclusions.** A three-tier ward table reproduces the pharmacokinetic model closely above 23 mL/min, while serum concentration monitoring remains necessary below that threshold.
:::
:::

## Introduction {#sec-intro sec-type=intro}

Aminoglycosides kill bacteria in proportion to peak serum concentration, and the ratio of peak to minimal inhibitory concentration predicts clinical response.[@moore1987] By contrast, nephrotoxicity and ototoxicity correlate with prolonged exposure to elevated trough levels between doses. Consolidating the daily dose into a single infusion, then waiting until serum concentrations clear before redosing, satisfies both targets; an extended-interval programme in 2,184 adults achieved a low rate of nephrotoxicity.[@nicolau1995]

Because gentamicin is eliminated almost exclusively by glomerular filtration, the required wait scales inversely with renal function: a patient with half of normal clearance retains the drug roughly twice as long. Bedside protocols therefore estimate renal function before the first dose and extend the dosing interval across discrete clearance bands. We examined how a single linear elimination model maps onto the intervals printed in a practical ward protocol, and identified the threshold at which fixed intervals break down.

## Methods {#sec-methods sec-type=methods}

This simulation was constructed for the Postext Cookbook using illustrative pharmacokinetic parameters and virtual patients; its output is not clinical dosing guidance.

### Renal function

Creatinine clearance $\mathrm{CrCl}$, in mL/min, was estimated from age, body weight $W$ in kg and serum creatinine $S_{\mathrm{Cr}}$ in mg/dL using the Cockcroft–Gault equation,[@cockcroft1976] multiplied by 0.85 for women:

$$
\mathrm{CrCl} = \frac{(140 - \mathrm{age}) \, W}{72 \, S_{\mathrm{Cr}}} \label{eq:cg}
$$

### Pharmacokinetic model

The first-order elimination rate constant $k_e$, in h^−1^, was modelled as a linear function of creatinine clearance:

$$
k_e = 0.0024 \, \mathrm{CrCl} + 0.01 \label{eq:ke}
$$

Following a 30-minute intravenous infusion reaching a target peak $C_{\max}$, serum concentrations decline monoexponentially as in a single compartment[@sawchuk1976]:

$$
C(t) = C_{\max} \, e^{-k_e t} \label{eq:decay}
$$

Solving \eqref{eq:decay} for the time required to reach a target trough $C_{\min}$, and adding the infusion duration $t_{\mathrm{inf}} = 0.5\text{ h}$, yields the minimum dosing interval:

$$
\tau = \frac{\ln(C_{\max} / C_{\min})}{k_e} + t_{\mathrm{inf}} \label{eq:tau}
$$

### Simulation

We generated 500 virtual adults aged 18 to 90 years, balanced by sex, with body weights and serum creatinine levels spanning clearances from 20 to 120 mL/min by \eqref{eq:cg}. For each subject we calculated $k_e$ from \eqref{eq:ke}, half-life $t_{1/2} = \ln 2 / k_e$, and $\tau$ from \eqref{eq:tau} with $C_{\max} = 20$ mg/L and $C_{\min} = 1$ mg/L, rounding $\tau$ upward to 24, 36 or 48 hours.

## Results {#sec-results sec-type=results}

Across the simulated range, the elimination half-life rose more than fivefold from 2.3 hours at 120 mL/min to 12.0 hours at 20 mL/min, pushing the minimum interval from 10.6 to 52.2 hours (:ref{id="tbl-intervals"}). Every subject with clearance of 49 mL/min or higher cleared gentamicin below 1 mg/L within 24 hours. Between 31 and 48 mL/min the interval rounded to 36 hours, and between 23 and 30 mL/min to 48 hours. Below 23 mL/min, $\tau$ exceeded 48 hours and no fixed schedule kept troughs under 1 mg/L.

::resource{id="tbl-intervals"}

Serum concentration trajectories (:ref{id="fig-decay"}) show why the protocol bands narrow sharply at lower clearances. At 100 and 60 mL/min the decay curves cross the 1 mg/L trough limit well before 24 hours, leaving ample washout time. At 40 and 30 mL/min the curves flatten into the 24–36 and 36–48 hour windows, whereas at 20 mL/min serum concentration remains at 1.24 mg/L even 48 hours after infusion.

::resource{id="fig-decay"}

## Discussion {#sec-discussion sec-type=discussion}

A single linear relation between renal clearance and elimination reproduces the three dosing bands—every 24, 36 or 48 hours—used in many hospital protocols, while delineating the renal threshold below which fixed intervals cease to protect against trough accumulation. The bands are broad at normal clearance and compress steeply below 40 mL/min because \eqref{eq:tau} varies inversely with $k_e$: halving elimination doubles the washout time, so small errors in estimated clearance produce large swings in the required interval.

Two clinical limitations follow directly from the model structure. First, single-compartment kinetics omit inter-individual variation in volume of distribution, which expands in sepsis, oedema and burns and alters the initial peak. Second, the Cockcroft–Gault equation loses accuracy in unstable kidney injury, extremes of body mass and older adults with low muscle mass—precisely the patients clustered near the 23 mL/min cutoff. For these patients, fixed protocol tables should give way to measured serum concentrations and individualised redosing.

:::paragraphs{style="back"}
:::acknowledgments
We thank the clinical pharmacy residents of Riverside University Hospital for cross-checking the ward protocol bands against the simulation output.
:::

:::data-availability
The simulation script and the 500 virtual patient records are available from the corresponding author upon reasonable request.
:::

:::conflict
The authors declare no competing interests.
:::
:::

## References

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
