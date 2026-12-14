---
title: "The Normal Distribution"
author: "A Statistics Primer"
---

# The Normal Distribution {kicker="Chapter 3"}

Measure the heights of a thousand adults, the errors of a thousand readings of the same instrument or the weights of a thousand loaves from one bakery, and the values pile up the same way: most of them near the middle, fewer and fewer towards either side, in a curve shaped like a bell. That curve is the normal distribution. A variable that follows it is written <math><mi>X</mi><mo>∼</mo><mi mathvariant="script">N</mi><mo stretchy="false">(</mo><mi>μ</mi><mo>,</mo><msup><mi>σ</mi><mn>2</mn></msup><mo stretchy="false">)</mo></math>, where <math><mi>μ</mi></math> is the mean and <math><mi>σ</mi></math> the standard deviation.

## The density

The height of the bell at each value <math><mi>x</mi></math> is given by the density

<math display="block" id="eq:density" xmlns="http://www.w3.org/1998/Math/MathML" alttext="{\displaystyle f(x)={\frac {1}{\sigma {\sqrt {2\pi }}}}e^{-{\frac {1}{2}}\left({\frac {x-\mu }{\sigma }}\right)^{2}}}"><semantics><mrow class="MJX-TeXAtom-ORD"><mstyle displaystyle="true" scriptlevel="0"><mi>f</mi><mo stretchy="false">(</mo><mi>x</mi><mo stretchy="false">)</mo><mo>=</mo><mrow class="MJX-TeXAtom-ORD"><mfrac><mn>1</mn><mrow><mi>&#x03C3;<!-- σ --></mi><mrow class="MJX-TeXAtom-ORD"><msqrt><mn>2</mn><mi>&#x03C0;<!-- π --></mi></msqrt></mrow></mrow></mfrac></mrow><msup><mi>e</mi><mrow class="MJX-TeXAtom-ORD"><mo>&#x2212;<!-- − --></mo><mrow class="MJX-TeXAtom-ORD"><mfrac><mn>1</mn><mn>2</mn></mfrac></mrow><msup><mrow><mo>(</mo><mrow class="MJX-TeXAtom-ORD"><mfrac><mrow><mi>x</mi><mo>&#x2212;<!-- − --></mo><mi>&#x03BC;<!-- μ --></mi></mrow><mi>&#x03C3;<!-- σ --></mi></mfrac></mrow><mo>)</mo></mrow><mrow class="MJX-TeXAtom-ORD"><mn>2</mn></mrow></msup></mrow></msup></mstyle></mrow><annotation encoding="application/x-tex">{\displaystyle f(x)={\frac {1}{\sigma {\sqrt {2\pi }}}}e^{-{\frac {1}{2}}\left({\frac {x-\mu }{\sigma }}\right)^{2}}}</annotation></semantics></math>

The mean <math><mi>μ</mi></math> places the peak and the standard deviation <math><mi>σ</mi></math> sets the width: the curve changes from bending down to bending up at <math><mi>μ</mi><mo>±</mo><mi>σ</mi></math>, one standard deviation either side of the peak. The constant in front of the exponential makes the whole area under the curve equal to one, as it must be for a probability.

## Standard scores

Every normal variable becomes the same one after a change of units. Subtract the mean and divide by the standard deviation, <math><mi>Z</mi><mo>=</mo><mfrac><mrow><mi>X</mi><mo>−</mo><mi>μ</mi></mrow><mi>σ</mi></mfrac></math>, and the result follows <math><mi mathvariant="script">N</mi><mo stretchy="false">(</mo><mn>0</mn><mo>,</mo><mn>1</mn><mo stretchy="false">)</mo></math>, the standard normal distribution. A value's standard score says how many standard deviations it lies from the mean, so a score of 2 is equally unusual for heights in centimetres and for errors in microns.

## The 68–95–99.7 rule

For the standard normal the probabilities of falling within one, two and three standard deviations of the mean are

<mml:math display="block" id="eq:rule"><mml:mtable columnalign="right left"><mml:mtr><mml:mtd><mml:mi>P</mml:mi><mml:mo stretchy="false">(</mml:mo><mml:mo>|</mml:mo><mml:mi>Z</mml:mi><mml:mo>|</mml:mo><mml:mo>≤</mml:mo><mml:mn>1</mml:mn><mml:mo stretchy="false">)</mml:mo></mml:mtd><mml:mtd><mml:mo>≈</mml:mo><mml:mn>0.6827</mml:mn></mml:mtd></mml:mtr><mml:mtr><mml:mtd><mml:mi>P</mml:mi><mml:mo stretchy="false">(</mml:mo><mml:mo>|</mml:mo><mml:mi>Z</mml:mi><mml:mo>|</mml:mo><mml:mo>≤</mml:mo><mml:mn>2</mml:mn><mml:mo stretchy="false">)</mml:mo></mml:mtd><mml:mtd><mml:mo>≈</mml:mo><mml:mn>0.9545</mml:mn></mml:mtd></mml:mtr><mml:mtr><mml:mtd><mml:mi>P</mml:mi><mml:mo stretchy="false">(</mml:mo><mml:mo>|</mml:mo><mml:mi>Z</mml:mi><mml:mo>|</mml:mo><mml:mo>≤</mml:mo><mml:mn>3</mml:mn><mml:mo stretchy="false">)</mml:mo></mml:mtd><mml:mtd><mml:mo>≈</mml:mo><mml:mn>0.9973</mml:mn></mml:mtd></mml:mtr></mml:mtable></mml:math>

By \eqref{eq:rule} about two values in three fall within one standard deviation of the mean, and fewer than three in a thousand fall more than three away. A reading three standard deviations out is worth a second look before it is taken as true.

## Two variables

Two normal variables measured on the same subjects, such as the height and the arm span of each adult, are described by their means and by the covariance matrix

<math display="block" id="eq:cov"><mi mathvariant="normal">Σ</mi><mo>=</mo><mrow><mo>(</mo><mtable><mtr><mtd><msubsup><mi>σ</mi><mn>1</mn><mn>2</mn></msubsup></mtd><mtd><mi>ρ</mi><msub><mi>σ</mi><mn>1</mn></msub><msub><mi>σ</mi><mn>2</mn></msub></mtd></mtr><mtr><mtd><mi>ρ</mi><msub><mi>σ</mi><mn>1</mn></msub><msub><mi>σ</mi><mn>2</mn></msub></mtd><mtd><msubsup><mi>σ</mi><mn>2</mn><mn>2</mn></msubsup></mtd></mtr></mtable><mo>)</mo></mrow></math>

where <math><mi>ρ</mi></math> is the correlation between them. Its diagonal holds the two variances; the corner entries say how much the variables move together. For variables that are jointly normal, and only for them, a correlation <math><mi>ρ</mi><mo>=</mo><mn>0</mn></math> means that they are independent.

:::paragraphs{style="source"}
The formulas of this chapter came in three ways. The density \eqref{eq:density} was pasted from an encyclopedia page that publishes each formula as MathML with the TeX it was written in, and Postext set it from that TeX. The rule \eqref{eq:rule} was copied from the XML of a journal article, its elements prefixed with mml. The covariance matrix \eqref{eq:cov} and the inline formulas were written by hand in presentation MathML.
:::
