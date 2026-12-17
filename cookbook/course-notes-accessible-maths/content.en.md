---
title: "Expectation and Variance"
author: "Introductory Statistics · Unit 4"
---

# Expectation and Variance {kicker="Unit 4 · Course notes" subtitle="Discrete and continuous means, spread, covariance, and tail bounds"}

These notes accompany the fourth unit of the course. They are written for every student in the class, including those reading with a screen reader or a braille display: each formula is drawn for sight and carries its own MathML and spoken reading, so it can be heard, stepped through term by term, or felt in Nemeth braille. Each reference names the equation or property it invokes instead of pointing vaguely above.

The notation follows the course standard. $\E[X]$ is the expectation of a random variable $X$, $\Var(X)$ its variance, $\Cov(X, Y)$ the covariance of two variables, and $\Prob(A)$ the probability of an event $A$. Each operator is defined once as a macro for the whole book, so it prints identically in every formula and reads aloud the same way.

## The expectation

For a discrete random variable taking values $x_1, x_2, \dots$ with probabilities $p_1, p_2, \dots$, the expectation is the weighted average of those values:

$$\E[X] = \sum_{i} x_i \, p_i \label{eq:discrete}$$

For a continuous variable with probability density $f$, the sum becomes an integral over the real line:

$$\E[X] = \int_{\R} x \, f(x) \dd{x} \label{eq:continuous}$$

Take a fair six-sided die. Each face from 1 to 6 appears with probability $1/6$, so by \eqref{eq:discrete} the expectation is $(1 + 2 + 3 + 4 + 5 + 6)/6 = 3.5$, a value the die never shows. Expectation acts as a centre of mass, not a most likely outcome.

### Linearity

:::callout{style="result" title="Theorem 4.1"}
For any random variables $X$ and $Y$ and any real constants $a$ and $b$,

$$\E[aX + bY] = a\,\E[X] + b\,\E[Y] \label{eq:linear}$$

whether or not $X$ and $Y$ are independent.
:::

Most calculations in this unit come down to linearity \eqref{eq:linear}. The expected total of a hundred fair dice is a hundred times $3.5$, or $350$, with no need to list the joint outcomes.

## The variance

The variance measures how widely a variable spreads around its mean $\mu = \E[X]$. It is the expected squared distance from that mean:

:::callout{style="result" title="Definition 4.2"}
$$\Var(X) = \E\big[(X - \mu)^2\big] = \E[X^2] - \mu^2 \label{eq:variance}$$
:::

The second form of \eqref{eq:variance} is the one to compute with. For a fair die, $\E[X^2] = 91/6$, which gives $\Var(X) = 91/6 - 3.5^2 = 35/12$. The standard deviation $\sigma = \sqrt{\Var(X)}$ stays in the units of $X$, about $1.71$ for the die.

### Sums of variables

Unlike expectation, the variance of a sum depends on how two variables move together:

$$\Var(X + Y) = \Var(X) + \Var(Y) + 2\Cov(X, Y) \label{eq:sum}$$

:::paragraphs{style="continuation"}
where $\Cov(X, Y) = \E\big[(X - \E[X])(Y - \E[Y])\big]$. When $X$ and $Y$ are independent, their covariance vanishes and variances add.
:::

## Two inequalities

Expectation and variance alone bound the probability of a large deviation from the mean, regardless of the distribution's shape.

:::callout{style="result" title="Theorem 4.3 · Markov and Chebyshev"}
For any non-negative variable $X$ and any $a > 0$, Markov's inequality states:

$$\Prob(X \ge a) \le \frac{\E[X]}{a} \label{eq:markov}$$

Applying \eqref{eq:markov} to the squared distance $(X - \mu)^2$ gives Chebyshev's inequality for any $k > 0$:

$$\Prob\big(\abs{X - \mu} \ge k\sigma\big) \le \frac{1}{k^2} \label{eq:chebyshev}$$
:::

Setting $k = 2$ in Chebyshev's inequality \eqref{eq:chebyshev} guarantees that no distribution places more than one quarter of its probability two standard deviations or further from its mean (:ref{id="chebyshev"}).

::resource{id="chebyshev"}

## Exercises

1. A fair coin is tossed three times and $X$ counts the heads. Find $\E[X]$ and $\Var(X)$ from \eqref{eq:discrete} and \eqref{eq:variance}, then verify both by writing $X$ as a sum of three indicators and using linearity \eqref{eq:linear} and \eqref{eq:sum}.
2. Show that $\Var(aX + b) = a^2\,\Var(X)$ for any real constants $a$ and $b$.
3. A variable has mean $10$ and standard deviation $2$. Use Chebyshev's inequality \eqref{eq:chebyshev} to bound $\Prob(\abs{X - 10} \ge 5)$.

:::paragraphs{style="colophon"}
Every formula in these notes is written once in TeX using the course macros $\E$, $\Var$, $\Cov$, $\Prob$, $\R$, $\abs{\cdot}$, and $\dd{x}$. The tagged PDF names each formula by its spoken reading and describes :ref{id="chebyshev"}; HTML and EPUB carry MathML beside every drawing.
:::
