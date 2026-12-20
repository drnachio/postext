// Isolate explicit limit placement, fenced groups, function arguments
// and nested operators. Exercise both styles without changing the books.
const expressions = [
  "\\sum\\limits_{k=1}^n k",
  "\\sum\\nolimits_{i} x",
  "\\int\\limits_a^b t",
  "\\bigl(x+y\\bigr)",
  "\\Bigl[x + \\bigl(y\\bigr)\\Bigr]",
  "\\big(x\\big)",
  "\\bigl\\{x\\bigr.",
  "\\bigl[j,k\\bigr]+t",
  "\\bigl|x\\bigr|",
  "\\bigl(x+y",
  "\\left\\{x\\middle|x>2\\right\\}",
  "\\binom{n}{k}",
  "x\\;\\mathrm{kg}",
  "\\begin{aligned}a&=b\\\\c&=d\\end{aligned}",
  "\\sum_{k=1}^n \\bigl[x_i + x_j\\bigr] + 4",
  "\\left|\\sin\\left(x\\right)\\right|",
  "\\sin{x}\\cos y",
  "\\left. f(x)\\right|_a^b",
  "\\sum \\sum x",
  "\\sum_{i}(y+z)",
  "\\frac{\\sum_{i=1}^{n} x_i}{n}",
  "\\prod_{j} Z",
  "\\left(\\frac ab\\right)^{2}",
  "\\sum_{k=0}^n\\binom nk",
  "\\sum_{k=0}^n\\Bigl(x\\bigl(y+z\\bigr)\\Bigr)",
  "\\Bigl\\langle f,g\\Bigr\\rangle",
  "\\sum_{i}\\left(a_i+b_i\\right)",
  "\\sum\\limits_{i} a_i + c",
];
for (const tex of expressions) {
  for (const display of [false, true]) console.log(JSON.stringify({tex, display, occurrences: 1}));
}
