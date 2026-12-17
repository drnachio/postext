---
title: "La temperatura de la mañana y los primeros vuelos de pecoreo de los abejorros en un prado de montaña"
article:
  type: "research-article"
  shortTitle: "Vuelos de abejorros y temperatura matinal"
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
  license: { type: "CC-BY-4.0", statement: "Acceso abierto con la licencia Creative Commons Atribución 4.0 Internacional (CC BY 4.0)." }
  copyright: { holder: "Los autores", year: "2026" }
  keywords: ["abejorros", "inicio del pecoreo", "temperatura del aire", "prado de montaña", "regresión logística"]
  subjects: ["Artículo de investigación"]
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

# La temperatura de la mañana y los primeros vuelos de pecoreo de los abejorros en un prado de montaña

:::abstract{title="Resumen"}
:::paragraphs{style="abstract"}
Los abejorros vuelan con aire demasiado frío para la mayoría de las abejas porque calientan los músculos de vuelo antes de despegar, pero en un prado de montaña la primera hora de luz suele ser más fría que cualquier umbral medido en laboratorio. Recorrimos 24 transectos cada media hora entre las 05:30 y las 08:30 durante 18 mañanas de verano y contamos los abejorros posados en flores junto con la temperatura del aire a la sombra. La proporción de transectos ocupados creció según una curva logística de la temperatura y alcanzó la mitad a 9,4 °C. Por debajo de 7 °C casi no hubo abejorros, cualquiera que fuera la luz. En este prado, el pecoreo empieza cuando lo decide la temperatura, no el amanecer.
:::
:::

## Introducción {#sec-intro sec-type=intro}

Un abejorro tirita antes de volar. Al contraer sus músculos de vuelo unos contra otros eleva la temperatura del tórax hasta unos 30 °C con aire próximo a la helada, lo que le permite pecorear en mañanas en que las abejas melíferas permanecen en la colmena [@heinrich1979]. Sin embargo, calentarse cuesta néctar, y un abejorro que sale demasiado pronto gasta más energía de la que le devuelven las flores. En jardines de tierras bajas se observó que los abejorros aventajan con mayor claridad a las demás abejas en las horas más frescas [@corbet1993].

Los prados de montaña son aún más fríos. En una noche despejada de verano, el aire junto al suelo cae a pocos grados sobre cero y las flores se abren mucho antes de que se temple. Si los abejorros esperan al calor y no a la luz, las primeras flores del día reciben pocos polinizadores, y un clima más cálido adelantaría el inicio del pecoreo con cada grado.

Nos preguntamos a qué temperatura del aire empiezan a pecorear los abejorros en un prado de siega de montaña y si la luz añade algo una vez descontada la temperatura.

## Métodos {#sec-methods sec-type=methods}

### Lugar y transectos

El prado estudiado se sitúa a 410 m, en una ladera orientada al norte sobre Fellhead, y se siega a finales de julio. Marcamos 24 transectos de 50 m, separados al menos 20 m, sobre la pradera en flor de trébol rojo, cuernecillo y centaurea.

### Recuentos

Durante 18 mañanas entre el 9 de junio y el 11 de julio de 2025, dos observadores recorrieron cada transecto a paso constante cada media hora, de 05:30 a 08:30, y contaron los abejorros en flores a menos de un metro de la línea. Un registrador a la sombra, a 1 m del suelo, anotó la temperatura del aire y un sensor contiguo registró la irradiancia. Los ejemplares se identificaron hasta especie siempre que fue posible; *Bombus pascuorum*, *B. lapidarius* y *B. pratorum* sumaron el 91 % de los registros [@goulson2010].

### Análisis

En cada recorrido marcamos un transecto como ocupado si tenía al menos un abejorro, y modelizamos la probabilidad $p$ de ocupación como función logística de la temperatura del aire $T$:

$$
p(T) = \frac{1}{1 + e^{-(\beta_0 + \beta_1 T)}} \label{eq:logistic}
$$

La temperatura a la que la mitad de los transectos están ocupados se obtiene al hacer $p = 0{,}5$ en \eqref{eq:logistic}:

$$
T_{50} = -\frac{\beta_0}{\beta_1} \label{eq:onset}
$$

El modelo se ajustó por máxima verosimilitud con la mañana como efecto aleatorio, y se añadió la irradiancia como segundo término para comprobar si explicaba algo más que la temperatura.

## Resultados {#sec-results sec-type=results}

Registramos 1846 abejorros en 3024 recorridos de transecto. Los recuentos medios subieron deprisa entre las 06:00 y las 07:30, mientras el aire se calentaba unos 4 °C (:ref{id="tbl-counts"}).

::resource{id="tbl-counts"}

El modelo logístico dio $\beta_0 = -8{,}08$ y $\beta_1 = 0{,}86$ por °C, de modo que, por \eqref{eq:onset}, la mitad de los transectos estaban ocupados a $T_{50} = 9{,}4$ °C (intervalo de confianza del 95 %, de 8,9 a 9,9 °C). Por debajo de 7 °C, menos de un transecto de cada diez tenía algún abejorro. Añadir la irradiancia no mejoró el modelo (prueba de razón de verosimilitudes, $\chi^2 = 1{,}2$, $P = 0{,}27$): en las mañanas nubladas los abejorros salieron tarde, pero no más tarde de lo que predecía la temperatura sola.

## Discusión {#sec-discussion sec-type=discussion}

En este prado, el inicio del pecoreo siguió a la temperatura del aire, sin efecto adicional de la luz. El umbral de unos 9 °C cae dentro del intervalo en que los abejorros de jardines de tierras bajas superaban a las demás abejas [@corbet1993], lo que indica que el coste energético de calentarse, y no la claridad de la mañana, decide cuándo salen del nido.

Conviene señalar dos limitaciones. Registramos la temperatura del aire a la sombra y a una sola altura, mientras que los abejorros se calientan más deprisa al sol, por lo que el umbral real en flores soleadas puede situarse por debajo de nuestra estima. Además, un solo prado en un verano no muestra cómo varía el umbral entre años; un seguimiento en varias laderas comprobaría si el inicio del pecoreo se adelanta con cada grado de calentamiento, como predice el modelo.

:::paragraphs{style="back"}
:::acknowledgments
Agradecemos a los agricultores de Low Moss el acceso al prado y que retrasaran una semana la siega.
:::

:::data-availability
Los recuentos y los registros térmicos están disponibles a petición de la autora de correspondencia.
:::

:::conflict
Los autores declaran que no tienen conflictos de intereses.
:::
:::

## Referencias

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
