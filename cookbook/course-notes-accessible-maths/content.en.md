---
title: "Expectation and Variance"
author: "Introductory Statistics · Unit 4"
---

# Expectation and Variance {kicker="Unit 4 · Course notes"}

These notes go with the fourth unit of the course. They are written for every student in it, including the ones who read them with a screen reader or a braille display: each formula on these pages is drawn for the eye and carries its own MathML and a spoken reading, so it can be heard, stepped through term by term, or felt in Nemeth braille. Nothing in the text says “see the formula above” without saying what the formula is.

The notation is the course's own. $\E[X]$ is the expectation of a random variable $X$, $\Var(X)$ its variance, $\Cov(X, Y)$ the covariance of two variables and $\Prob(A)$ the probability of an event $A$. Each of them is a command defined once for the whole book, so it is written the same way in every formula and read the same way aloud.

## The expectation

For a discrete random variable that takes the values $x_1, x_2, \dots$ with probabilities $p_1, p_2, \dots$, the expectation is the average of the values, each weighted by its probability:

$$\E[X] = \sum_{i} x_i \, p_i \label{eq:discrete}$$

For a continuous variable with density $f$, the sum becomes an integral over the real line:

$$\E[X] = \int_{\R} x \, f(x) \dd{x} \label{eq:continuous}$$

A fair die gives a first example. Each face from 1 to 6 comes up with probability $\frac{1}{6}$, so by \eqref{eq:discrete} the expectation is $\frac{1 + 2 + 3 + 4 + 5 + 6}{6} = 3.5$, a value the die never shows. The expectation is a centre of mass, not a likely outcome.

### Linearity

Expectation is linear. For any two random variables and any constants $a$ and $b$,

$$\E[aX + bY] = a\,\E[X] + b\,\E[Y] \label{eq:linear}$$

whether or not $X$ and $Y$ are independent. Most of the calculations in this unit come down to \eqref{eq:linear}: the expected total of a hundred dice is a hundred times $3.5$, with no need to list the outcomes.

## The variance

The variance measures how far a variable tends to fall from its expectation. It is the expected squared distance from the mean $\mu = \E[X]$:

$$\Var(X) = \E\big[(X - \mu)^2\big] = \E[X^2] - \mu^2 \label{eq:variance}$$

The second form is the one to compute with. For the die, $\E[X^2] = \frac{91}{6}$, so $\Var(X) = \frac{91}{6} - 3.5^2 = \frac{35}{12}$. The standard deviation $\sigma = \sqrt{\Var(X)}$ is in the same units as $X$ itself, about $1.71$ for the die.

### Sums of variables

Unlike the expectation, the variance of a sum depends on how the variables move together:

$$\Var(X + Y) = \Var(X) + \Var(Y) + 2\Cov(X, Y) \label{eq:sum}$$

where $\Cov(X, Y) = \E\big[(X - \E[X])(Y - \E[Y])\big]$. When $X$ and $Y$ are independent the covariance is zero and the variances add.

## Two inequalities

The expectation and the variance alone already bound the probability of a large deviation. Markov's inequality holds for any variable that takes no negative values and any $a > 0$:

$$\Prob(X \ge a) \le \frac{\E[X]}{a}$$

Chebyshev's inequality applies it to the squared distance from the mean, for any $k > 0$:

$$\Prob\big(\abs{X - \mu} \ge k\sigma\big) \le \frac{1}{k^2}$$

With $k = 2$, no distribution puts more than a quarter of its probability two standard deviations or further from its mean.

## Exercises

1. A coin is tossed three times and $X$ counts the heads. Find $\E[X]$ and $\Var(X)$ from \eqref{eq:discrete} and \eqref{eq:variance}, then again by writing $X$ as a sum of three variables and using \eqref{eq:linear} and \eqref{eq:sum}.
2. Show that $\Var(aX + b) = a^2 \Var(X)$ for any constants $a$ and $b$.
3. A variable has mean $10$ and standard deviation $2$. What does Chebyshev's inequality say about $\Prob(\abs{X - 10} \ge 5)$?

:::paragraphs{style="colophon"}
Every formula in these notes is written once in TeX. The commands $\E$, $\Var$, $\Cov$, $\Prob$, $\R$, $\abs{\cdot}$ and $\dd{x}$ are the course's macros, defined in the book's settings. The PDF names each formula by its spoken reading; the HTML and EPUB editions carry its MathML beside the drawing.
:::
