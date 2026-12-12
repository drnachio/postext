---
title: "Esperanza y varianza"
author: "Estadística básica · Unidad 4"
---

# Esperanza y varianza {kicker="Unidad 4 · Apuntes del curso"}

Estos apuntes acompañan la cuarta unidad del curso. Están escritos para todos sus estudiantes, también para quienes los leen con un lector de pantalla o una línea braille: cada fórmula de estas páginas se dibuja para la vista y lleva su propio MathML y una lectura hablada, de modo que se puede escuchar, recorrer término a término o leer en braille. El texto nunca dice «véase la fórmula anterior» sin decir qué fórmula es.

La notación es la del curso. $\E[X]$ es la esperanza de una variable aleatoria $X$, $\Var(X)$ su varianza, $\Cov(X, Y)$ la covarianza de dos variables y $\Prob(A)$ la probabilidad de un suceso $A$. Cada una es una orden definida una sola vez para todo el libro, así que se escribe igual en todas las fórmulas y se lee igual en voz alta.

## La esperanza

Para una variable aleatoria discreta que toma los valores $x_1, x_2, \dots$ con probabilidades $p_1, p_2, \dots$, la esperanza es la media de los valores, cada uno ponderado por su probabilidad:

$$\E[X] = \sum_{i} x_i \, p_i \label{eq:discreta}$$

Para una variable continua con densidad $f$, la suma se convierte en una integral sobre la recta real:

$$\E[X] = \int_{\R} x \, f(x) \dd{x} \label{eq:continua}$$

Un dado equilibrado sirve de primer ejemplo. Cada cara del 1 al 6 sale con probabilidad $\frac{1}{6}$, así que por \eqref{eq:discreta} la esperanza es $\frac{1 + 2 + 3 + 4 + 5 + 6}{6} = 3{,}5$, un valor que el dado nunca muestra. La esperanza es un centro de masas, no un resultado probable.

### Linealidad

La esperanza es lineal. Para dos variables aleatorias cualesquiera y constantes $a$ y $b$,

$$\E[aX + bY] = a\,\E[X] + b\,\E[Y] \label{eq:lineal}$$

sean o no independientes $X$ e $Y$. Casi todos los cálculos de esta unidad se reducen a \eqref{eq:lineal}: el total esperado de cien dados es cien veces $3{,}5$, sin necesidad de enumerar los resultados.

## La varianza

La varianza mide cuánto tiende a alejarse una variable de su esperanza. Es la distancia al cuadrado esperada respecto de la media $\mu = \E[X]$:

$$\Var(X) = \E\big[(X - \mu)^2\big] = \E[X^2] - \mu^2 \label{eq:varianza}$$

La segunda forma es la que se usa para calcular. Para el dado, $\E[X^2] = \frac{91}{6}$, luego $\Var(X) = \frac{91}{6} - 3{,}5^2 = \frac{35}{12}$. La desviación típica $\sigma = \sqrt{\Var(X)}$ está en las mismas unidades que $X$, unos $1{,}71$ para el dado.

### Sumas de variables

A diferencia de la esperanza, la varianza de una suma depende de cómo varían juntas las variables:

$$\Var(X + Y) = \Var(X) + \Var(Y) + 2\Cov(X, Y) \label{eq:suma}$$

donde $\Cov(X, Y) = \E\big[(X - \E[X])(Y - \E[Y])\big]$. Si $X$ e $Y$ son independientes, la covarianza es cero y las varianzas se suman.

## Dos desigualdades

La esperanza y la varianza bastan para acotar la probabilidad de una desviación grande. La desigualdad de Márkov vale para toda variable que no toma valores negativos y todo $a > 0$:

$$\Prob(X \ge a) \le \frac{\E[X]}{a}$$

La desigualdad de Chebyshov la aplica a la distancia al cuadrado respecto de la media, para todo $k > 0$:

$$\Prob\big(\abs{X - \mu} \ge k\sigma\big) \le \frac{1}{k^2}$$

Con $k = 2$, ninguna distribución pone más de una cuarta parte de su probabilidad a dos desviaciones típicas o más de su media.

## Ejercicios

1. Se lanza una moneda tres veces y $X$ cuenta las caras. Halla $\E[X]$ y $\Var(X)$ a partir de \eqref{eq:discreta} y \eqref{eq:varianza}, y después otra vez escribiendo $X$ como suma de tres variables y usando \eqref{eq:lineal} y \eqref{eq:suma}.
2. Demuestra que $\Var(aX + b) = a^2 \Var(X)$ para constantes cualesquiera $a$ y $b$.
3. Una variable tiene media $10$ y desviación típica $2$. ¿Qué dice la desigualdad de Chebyshov sobre $\Prob(\abs{X - 10} \ge 5)$?

:::paragraphs{style="colophon"}
Cada fórmula de estos apuntes se escribe una sola vez en TeX. Las órdenes $\E$, $\Var$, $\Cov$, $\Prob$, $\R$, $\abs{\cdot}$ y $\dd{x}$ son macros del curso, definidas en los ajustes del libro. El PDF nombra cada fórmula por su lectura hablada; las ediciones HTML y EPUB llevan su MathML junto al dibujo.
:::
