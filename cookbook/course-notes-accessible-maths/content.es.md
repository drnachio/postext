---
title: "Esperanza y varianza"
author: "Estadística básica · Unidad 4"
---

# Esperanza y varianza {kicker="Unidad 4 · Apuntes del curso" subtitle="Medias discretas y continuas, dispersión, covarianza y cotas de cola"}

Estos apuntes acompañan la cuarta unidad del curso. Están pensados para toda la clase, también para quienes leen con un lector de pantalla o una línea braille: cada fórmula se dibuja para la vista y lleva su propio MathML y una lectura hablada, de modo que se puede escuchar, recorrer término a término o leer en braille. Las referencias nombran siempre la ecuación o propiedad que invocan, en lugar de remitir sin más a «lo de arriba».

La notación sigue el convenio del curso. $\E[X]$ es la esperanza de una variable aleatoria $X$, $\Var(X)$ su varianza, $\Cov(X, Y)$ la covarianza de dos variables y $\Prob(A)$ la probabilidad de un suceso $A$. Cada operador se define una sola vez como macro para todo el libro, así que se compone igual en cada fórmula y se lee igual en voz alta.

## La esperanza

Para una variable aleatoria discreta que toma los valores $x_1, x_2, \dots$ con probabilidades $p_1, p_2, \dots$, la esperanza es la media ponderada de esos valores:

$$\E[X] = \sum_{i} x_i \, p_i \label{eq:discreta}$$

Para una variable continua con función de densidad $f$, la suma pasa a ser una integral sobre la recta real:

$$\E[X] = \int_{\R} x \, f(x) \dd{x} \label{eq:continua}$$

Un dado equilibrado de seis caras sirve de primer ejemplo. Cada cara del 1 al 6 sale con probabilidad $1/6$, así que por \eqref{eq:discreta} la esperanza vale $(1 + 2 + 3 + 4 + 5 + 6)/6 = 3{,}5$, un valor que el dado nunca muestra. La esperanza actúa como centro de masas, no como resultado probable.

### Linealidad

:::callout{style="result" title="Teorema 4.1"}
Para dos variables aleatorias cualesquiera $X$ e $Y$ y cualesquiera constantes reales $a$ y $b$,

$$\E[aX + bY] = a\,\E[X] + b\,\E[Y] \label{eq:lineal}$$

sean o no independientes $X$ e $Y$.
:::

Casi todos los cálculos de esta unidad se reducen a la linealidad \eqref{eq:lineal}. El total esperado de cien dados equilibrados es cien veces $3{,}5$, es decir $350$, sin enumerar los resultados conjuntos.

## La varianza

La varianza mide cuánto se dispersa una variable en torno a su media $\mu = \E[X]$. Es el valor esperado de la distancia al cuadrado respecto de esa media:

:::callout{style="result" title="Definición 4.2"}
$$\Var(X) = \E\big[(X - \mu)^2\big] = \E[X^2] - \mu^2 \label{eq:varianza}$$
:::

La segunda forma de \eqref{eq:varianza} es la más práctica para calcular. Para el dado, $\E[X^2] = 91/6$, de donde resulta $\Var(X) = 91/6 - 3{,}5^2 = 35/12$. La desviación típica $\sigma = \sqrt{\Var(X)}$ mantiene las unidades de $X$, unos $1{,}71$ para el dado.

### Sumas de variables

A diferencia de la esperanza, la varianza de una suma depende de cómo varían juntas las dos variables:

$$\Var(X + Y) = \Var(X) + \Var(Y) + 2\Cov(X, Y) \label{eq:suma}$$

:::paragraphs{style="continuation"}
donde $\Cov(X, Y) = \E\big[(X - \E[X])(Y - \E[Y])\big]$. Si $X$ e $Y$ son independientes, su covarianza se anula y las varianzas se suman.
:::

## Dos desigualdades

La esperanza y la varianza bastan para acotar la probabilidad de una desviación grande respecto de la media, sea cual sea la forma de la distribución.

:::callout{style="result" title="Teorema 4.3 · Márkov y Chebyshov"}
Para toda variable no negativa $X$ y todo $a > 0$, la desigualdad de Márkov establece:

$$\Prob(X \ge a) \le \frac{\E[X]}{a} \label{eq:markov}$$

Al aplicar \eqref{eq:markov} a la distancia al cuadrado $(X - \mu)^2$ se obtiene la desigualdad de Chebyshov para todo $k > 0$:

$$\Prob\big(\abs{X - \mu} \ge k\sigma\big) \le \frac{1}{k^2} \label{eq:chebyshov}$$
:::

Al fijar $k = 2$ en la desigualdad de Chebyshov \eqref{eq:chebyshov}, ninguna distribución concentra más de una cuarta parte de su probabilidad a dos desviaciones típicas o más de su media (:ref{id="chebyshev"}).

::resource{id="chebyshev"}

## Ejercicios

1. Se lanza una moneda equilibrada tres veces y $X$ cuenta las caras. Halla $\E[X]$ y $\Var(X)$ con \eqref{eq:discreta} y \eqref{eq:varianza}, y compruébalo escribiendo $X$ como suma de tres indicadoras mediante la linealidad \eqref{eq:lineal} y \eqref{eq:suma}.
2. Demuestra que $\Var(aX + b) = a^2\,\Var(X)$ para constantes reales cualesquiera $a$ y $b$.
3. Una variable tiene media $10$ y desviación típica $2$. Usa la desigualdad de Chebyshov \eqref{eq:chebyshov} para acotar $\Prob(\abs{X - 10} \ge 5)$.

:::paragraphs{style="colophon"}
Cada fórmula de estos apuntes se escribe una sola vez en TeX con las macros del curso $\E$, $\Var$, $\Cov$, $\Prob$, $\R$, $\abs{\cdot}$ y $\dd{x}$. El PDF etiquetado nombra cada fórmula por su lectura hablada y describe la :ref{id="chebyshev"}; HTML y EPUB llevan el MathML junto a cada dibujo.
:::
