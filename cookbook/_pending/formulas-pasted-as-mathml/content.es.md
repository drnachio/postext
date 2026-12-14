---
title: "La distribución normal"
author: "Introducción a la estadística"
---

# La distribución normal {kicker="Capítulo 3"}

Si se miden las estaturas de mil adultos, los errores de mil lecturas de un mismo instrumento o el peso de mil barras de pan de una misma panadería, los valores se agrupan de la misma manera: la mayoría cerca del centro y cada vez menos hacia los extremos, en una curva con forma de campana. Esa curva es la distribución normal. Una variable que la sigue se escribe <math><mi>X</mi><mo>∼</mo><mi mathvariant="script">N</mi><mo stretchy="false">(</mo><mi>μ</mi><mo>,</mo><msup><mi>σ</mi><mn>2</mn></msup><mo stretchy="false">)</mo></math>, donde <math><mi>μ</mi></math> es la media y <math><mi>σ</mi></math> la desviación típica.

## La densidad

La altura de la campana en cada valor <math><mi>x</mi></math> la da la densidad

<math display="block" id="eq:density" xmlns="http://www.w3.org/1998/Math/MathML" alttext="{\displaystyle f(x)={\frac {1}{\sigma {\sqrt {2\pi }}}}e^{-{\frac {1}{2}}\left({\frac {x-\mu }{\sigma }}\right)^{2}}}"><semantics><mrow class="MJX-TeXAtom-ORD"><mstyle displaystyle="true" scriptlevel="0"><mi>f</mi><mo stretchy="false">(</mo><mi>x</mi><mo stretchy="false">)</mo><mo>=</mo><mrow class="MJX-TeXAtom-ORD"><mfrac><mn>1</mn><mrow><mi>&#x03C3;<!-- σ --></mi><mrow class="MJX-TeXAtom-ORD"><msqrt><mn>2</mn><mi>&#x03C0;<!-- π --></mi></msqrt></mrow></mrow></mfrac></mrow><msup><mi>e</mi><mrow class="MJX-TeXAtom-ORD"><mo>&#x2212;<!-- − --></mo><mrow class="MJX-TeXAtom-ORD"><mfrac><mn>1</mn><mn>2</mn></mfrac></mrow><msup><mrow><mo>(</mo><mrow class="MJX-TeXAtom-ORD"><mfrac><mrow><mi>x</mi><mo>&#x2212;<!-- − --></mo><mi>&#x03BC;<!-- μ --></mi></mrow><mi>&#x03C3;<!-- σ --></mi></mfrac></mrow><mo>)</mo></mrow><mrow class="MJX-TeXAtom-ORD"><mn>2</mn></mrow></msup></mrow></msup></mstyle></mrow><annotation encoding="application/x-tex">{\displaystyle f(x)={\frac {1}{\sigma {\sqrt {2\pi }}}}e^{-{\frac {1}{2}}\left({\frac {x-\mu }{\sigma }}\right)^{2}}}</annotation></semantics></math>

La media <math><mi>μ</mi></math> sitúa el pico y la desviación típica <math><mi>σ</mi></math> fija la anchura: la curva pasa de cóncava a convexa en <math><mi>μ</mi><mo>±</mo><mi>σ</mi></math>, a una desviación típica a cada lado del pico. La constante que multiplica a la exponencial hace que el área total bajo la curva valga uno, como corresponde a una probabilidad.

## Puntuaciones tipificadas

Toda variable normal se convierte en la misma con un cambio de unidades. Se resta la media y se divide por la desviación típica, <math><mi>Z</mi><mo>=</mo><mfrac><mrow><mi>X</mi><mo>−</mo><mi>μ</mi></mrow><mi>σ</mi></mfrac></math>, y el resultado sigue una <math><mi mathvariant="script">N</mi><mo stretchy="false">(</mo><mn>0</mn><mo>,</mo><mn>1</mn><mo stretchy="false">)</mo></math>, la normal tipificada. La puntuación tipificada de un valor dice a cuántas desviaciones típicas está de la media, de modo que una puntuación de 2 es igual de rara en estaturas medidas en centímetros que en errores medidos en micras.

## La regla 68-95-99,7

En la normal tipificada, las probabilidades de caer a menos de una, dos y tres desviaciones típicas de la media son

<mml:math display="block" id="eq:rule"><mml:mtable columnalign="right left"><mml:mtr><mml:mtd><mml:mi>P</mml:mi><mml:mo stretchy="false">(</mml:mo><mml:mo>|</mml:mo><mml:mi>Z</mml:mi><mml:mo>|</mml:mo><mml:mo>≤</mml:mo><mml:mn>1</mml:mn><mml:mo stretchy="false">)</mml:mo></mml:mtd><mml:mtd><mml:mo>≈</mml:mo><mml:mn>0,6827</mml:mn></mml:mtd></mml:mtr><mml:mtr><mml:mtd><mml:mi>P</mml:mi><mml:mo stretchy="false">(</mml:mo><mml:mo>|</mml:mo><mml:mi>Z</mml:mi><mml:mo>|</mml:mo><mml:mo>≤</mml:mo><mml:mn>2</mml:mn><mml:mo stretchy="false">)</mml:mo></mml:mtd><mml:mtd><mml:mo>≈</mml:mo><mml:mn>0,9545</mml:mn></mml:mtd></mml:mtr><mml:mtr><mml:mtd><mml:mi>P</mml:mi><mml:mo stretchy="false">(</mml:mo><mml:mo>|</mml:mo><mml:mi>Z</mml:mi><mml:mo>|</mml:mo><mml:mo>≤</mml:mo><mml:mn>3</mml:mn><mml:mo stretchy="false">)</mml:mo></mml:mtd><mml:mtd><mml:mo>≈</mml:mo><mml:mn>0,9973</mml:mn></mml:mtd></mml:mtr></mml:mtable></mml:math>

Según \eqref{eq:rule}, unos dos valores de cada tres quedan a menos de una desviación típica de la media, y menos de tres de cada mil se alejan más de tres. Una lectura a tres desviaciones típicas merece una segunda comprobación antes de darla por buena.

## Dos variables

Dos variables normales medidas en los mismos individuos, como la estatura y la envergadura de cada adulto, se describen con sus medias y con la matriz de covarianzas

<math display="block" id="eq:cov"><mi mathvariant="normal">Σ</mi><mo>=</mo><mrow><mo>(</mo><mtable><mtr><mtd><msubsup><mi>σ</mi><mn>1</mn><mn>2</mn></msubsup></mtd><mtd><mi>ρ</mi><msub><mi>σ</mi><mn>1</mn></msub><msub><mi>σ</mi><mn>2</mn></msub></mtd></mtr><mtr><mtd><mi>ρ</mi><msub><mi>σ</mi><mn>1</mn></msub><msub><mi>σ</mi><mn>2</mn></msub></mtd><mtd><msubsup><mi>σ</mi><mn>2</mn><mn>2</mn></msubsup></mtd></mtr></mtable><mo>)</mo></mrow></math>

donde <math><mi>ρ</mi></math> es la correlación entre ellas. La diagonal contiene las dos varianzas; las esquinas dicen cuánto varían juntas. Para variables conjuntamente normales, y solo para ellas, una correlación <math><mi>ρ</mi><mo>=</mo><mn>0</mn></math> significa que son independientes.

:::paragraphs{style="source"}
Las fórmulas de este capítulo llegaron de tres maneras. La densidad \eqref{eq:density} se pegó de una página de enciclopedia que publica cada fórmula en MathML junto con el TeX en que se escribió, y Postext la compuso a partir de ese TeX. La regla \eqref{eq:rule} se copió del XML de un artículo de revista, con el prefijo mml en sus elementos. La matriz de covarianzas \eqref{eq:cov} y las fórmulas en línea se escribieron a mano en MathML de presentación.
:::
