// MathML input (#2105): the characters of MathML tokens written as TeX, and
// the named entities MathML documents use, which XML alone does not know.

/** A character of a token as TeX: Greek letters, operators, relations,
 *  arrows, dots, delimiters and letter-like symbols. A character not here
 *  is written as it is (MathJax reads Unicode). */
export const CHAR_TEX: Record<string, string> = {
  // Greek
  'α': '\\alpha', 'β': '\\beta', 'γ': '\\gamma', 'δ': '\\delta', 'ε': '\\varepsilon', 'ϵ': '\\epsilon',
  'ζ': '\\zeta', 'η': '\\eta', 'θ': '\\theta', 'ϑ': '\\vartheta', 'ι': '\\iota', 'κ': '\\kappa',
  'λ': '\\lambda', 'μ': '\\mu', 'ν': '\\nu', 'ξ': '\\xi', 'ο': 'o', 'π': '\\pi', 'ϖ': '\\varpi',
  'ρ': '\\rho', 'ϱ': '\\varrho', 'σ': '\\sigma', 'ς': '\\varsigma', 'τ': '\\tau', 'υ': '\\upsilon',
  'φ': '\\varphi', 'ϕ': '\\phi', 'χ': '\\chi', 'ψ': '\\psi', 'ω': '\\omega',
  'Γ': '\\Gamma', 'Δ': '\\Delta', 'Θ': '\\Theta', 'Λ': '\\Lambda', 'Ξ': '\\Xi', 'Π': '\\Pi',
  'Σ': '\\Sigma', 'Υ': '\\Upsilon', 'Φ': '\\Phi', 'Ψ': '\\Psi', 'Ω': '\\Omega',
  'Α': 'A', 'Β': 'B', 'Ε': 'E', 'Ζ': 'Z', 'Η': 'H', 'Ι': 'I', 'Κ': 'K', 'Μ': 'M', 'Ν': 'N', 'Ο': 'O', 'Ρ': 'P', 'Τ': 'T', 'Χ': 'X',
  // Binary operators
  '±': '\\pm', '∓': '\\mp', '×': '\\times', '⨯': '\\times', '÷': '\\div', '·': '\\cdot', '⋅': '\\cdot',
  '∘': '\\circ', '∙': '\\bullet', '•': '\\bullet', '∗': '*', '⋆': '\\star', '⊕': '\\oplus', '⊖': '\\ominus',
  '⊗': '\\otimes', '⊘': '\\oslash', '⊙': '\\odot', '∩': '\\cap', '∪': '\\cup', '⊓': '\\sqcap', '⊔': '\\sqcup',
  '∧': '\\land', '∨': '\\lor', '∖': '\\setminus', '∔': '\\dotplus', '⊎': '\\uplus', '†': '\\dagger', '‡': '\\ddagger',
  '−': '-', '∕': '/', '⁄': '/', '∣': '\\mid', '∤': '\\nmid', '∥': '\\parallel', '∦': '\\nparallel',
  // Relations
  '≤': '\\le', '≥': '\\ge', '≦': '\\leqq', '≧': '\\geqq', '⩽': '\\leqslant', '⩾': '\\geqslant',
  '≠': '\\ne', '≈': '\\approx', '≡': '\\equiv', '≅': '\\cong', '∼': '\\sim', '≃': '\\simeq', '≍': '\\asymp',
  '∝': '\\propto', '≪': '\\ll', '≫': '\\gg', '≺': '\\prec', '≻': '\\succ', '⪯': '\\preceq', '⪰': '\\succeq',
  '⊥': '\\perp', '⊂': '\\subset', '⊃': '\\supset', '⊆': '\\subseteq', '⊇': '\\supseteq', '⊄': '\\not\\subset',
  '⊊': '\\subsetneq', '⊋': '\\supsetneq', '∈': '\\in', '∉': '\\notin', '∋': '\\ni', '⊢': '\\vdash', '⊨': '\\models',
  '≜': '\\triangleq', '≔': ':=', '≐': '\\doteq', '∶': ':', '≮': '\\nless', '≯': '\\ngtr', '≰': '\\nleq', '≱': '\\ngeq',
  '≢': '\\not\\equiv', '≉': '\\not\\approx', '⊲': '\\lhd', '⊳': '\\rhd',
  // Arrows
  '→': '\\to', '←': '\\leftarrow', '↔': '\\leftrightarrow', '⇒': '\\Rightarrow', '⇐': '\\Leftarrow', '⇔': '\\Leftrightarrow',
  '↦': '\\mapsto', '↑': '\\uparrow', '↓': '\\downarrow', '↕': '\\updownarrow', '⇑': '\\Uparrow', '⇓': '\\Downarrow',
  '⟶': '\\longrightarrow', '⟵': '\\longleftarrow', '⟷': '\\longleftrightarrow', '⟹': '\\Longrightarrow',
  '⟸': '\\Longleftarrow', '⟺': '\\Longleftrightarrow', '⟼': '\\longmapsto', '↪': '\\hookrightarrow', '↩': '\\hookleftarrow',
  '⇀': '\\rightharpoonup', '↼': '\\leftharpoonup', '⇌': '\\rightleftharpoons', '⇋': '\\leftrightharpoons', '↗': '\\nearrow',
  '↘': '\\searrow', '↙': '\\swarrow', '↖': '\\nwarrow', '⇝': '\\leadsto',
  // Large operators
  '∑': '\\sum', '∏': '\\prod', '∐': '\\coprod', '∫': '\\int', '∬': '\\iint', '∭': '\\iiint', '∮': '\\oint',
  '⋃': '\\bigcup', '⋂': '\\bigcap', '⋁': '\\bigvee', '⋀': '\\bigwedge', '⨁': '\\bigoplus', '⨂': '\\bigotimes', '⨀': '\\bigodot',
  // Delimiters
  '{': '\\{', '}': '\\}', '⟨': '\\langle', '⟩': '\\rangle', '〈': '\\langle', '〉': '\\rangle', '⌊': '\\lfloor', '⌋': '\\rfloor',
  '⌈': '\\lceil', '⌉': '\\rceil', '‖': '\\|',
  // Dots and misc
  '…': '\\ldots', '⋯': '\\cdots', '⋮': '\\vdots', '⋱': '\\ddots', '∀': '\\forall', '∃': '\\exists', '∄': '\\nexists',
  '∂': '\\partial', '∇': '\\nabla', '∞': '\\infty', '∅': '\\emptyset', 'ℵ': '\\aleph', 'ℏ': '\\hbar', 'ℓ': '\\ell',
  '℘': '\\wp', 'ℜ': '\\Re', 'ℑ': '\\Im', '∠': '\\angle', '△': '\\triangle', '□': '\\square', '◻': '\\square',
  '∴': '\\therefore', '∵': '\\because', '∎': '\\blacksquare', '✓': '\\checkmark', '¬': '\\neg', '⊤': '\\top',
  '°': '^{\\circ}', '′': "'", '″': "''", '‴': "'''",
  'ℕ': '\\mathbb{N}', 'ℤ': '\\mathbb{Z}', 'ℚ': '\\mathbb{Q}', 'ℝ': '\\mathbb{R}', 'ℂ': '\\mathbb{C}', 'ℙ': '\\mathbb{P}', 'ℍ': '\\mathbb{H}',
  'ⅆ': 'd', 'ⅇ': 'e', 'ⅈ': 'i', 'ⅉ': 'j',
  // TeX's own special characters
  '%': '\\%', '#': '\\#', '&': '\\&', '_': '\\_', '$': '\\$', '\\': '\\backslash', '~': '\\sim', '^': '\\hat{}',
};

/** Characters that print nothing: function application, invisible times,
 *  separator and plus, zero-width spaces. */
export const INVISIBLE = new Set(['\u2061', '\u2062', '\u2063', '\u2064', '\u200b', '\u200c', '\u200d', '\ufeff']);

/** Operator names TeX has a command for (`\sin`), written as one in `mi`
 *  or `mo`. */
export const FUNCTIONS = new Set([
  'sin', 'cos', 'tan', 'cot', 'sec', 'csc', 'sinh', 'cosh', 'tanh', 'coth', 'arcsin', 'arccos', 'arctan',
  'log', 'ln', 'lg', 'exp', 'lim', 'liminf', 'limsup', 'max', 'min', 'sup', 'inf', 'det', 'arg', 'deg', 'dim',
  'gcd', 'hom', 'ker', 'Pr',
]);

/** Operators whose scripts stand under and over them in a display formula
 *  (TeX moves them on their own): `munder`/`munderover` on these is a
 *  sub/superscript. */
export const LIMIT_BASES = new Set([
  '\\sum', '\\prod', '\\coprod', '\\int', '\\iint', '\\iiint', '\\oint', '\\bigcup', '\\bigcap', '\\bigvee',
  '\\bigwedge', '\\bigoplus', '\\bigotimes', '\\bigodot', '\\lim', '\\liminf', '\\limsup', '\\max', '\\min',
  '\\sup', '\\inf', '\\det', '\\gcd', '\\Pr',
]);

/** Accents over a base (`mover accent`): the command for one letter and
 *  the wide one for longer bases. */
export const OVER_ACCENTS: Record<string, [string, string]> = {
  '^': ['\\hat', '\\widehat'], 'ˆ': ['\\hat', '\\widehat'], '\u0302': ['\\hat', '\\widehat'],
  '~': ['\\tilde', '\\widetilde'], '˜': ['\\tilde', '\\widetilde'], '\u0303': ['\\tilde', '\\widetilde'],
  '¯': ['\\bar', '\\overline'], '‾': ['\\bar', '\\overline'], 'ˉ': ['\\bar', '\\overline'], '\u0304': ['\\bar', '\\overline'], '―': ['\\overline', '\\overline'],
  '→': ['\\vec', '\\overrightarrow'], '\u20d7': ['\\vec', '\\overrightarrow'], '⟶': ['\\overrightarrow', '\\overrightarrow'],
  '←': ['\\overleftarrow', '\\overleftarrow'], '↔': ['\\overleftrightarrow', '\\overleftrightarrow'],
  '˙': ['\\dot', '\\dot'], '\u0307': ['\\dot', '\\dot'], '.': ['\\dot', '\\dot'], '¨': ['\\ddot', '\\ddot'], '\u0308': ['\\ddot', '\\ddot'],
  '\u20db': ['\\dddot', '\\dddot'], '˘': ['\\breve', '\\breve'], 'ˇ': ['\\check', '\\check'], '´': ['\\acute', '\\acute'],
  '`': ['\\grave', '\\grave'], '˚': ['\\mathring', '\\mathring'],
  '⏞': ['\\overbrace', '\\overbrace'], '︷': ['\\overbrace', '\\overbrace'],
};

/** Accents under a base (`munder accentunder`). */
export const UNDER_ACCENTS: Record<string, string> = {
  '_': '\\underline', '¯': '\\underline', '‾': '\\underline', '\u0332': '\\underline', '―': '\\underline',
  '⏟': '\\underbrace', '︸': '\\underbrace', '→': '\\underrightarrow', '←': '\\underleftarrow',
};

/** Stretchy arrows that carry words over or under them (`\xrightarrow`). */
export const EXTENSIBLE_ARROWS: Record<string, string> = {
  '→': '\\xrightarrow', '⟶': '\\xrightarrow', '←': '\\xleftarrow', '⟵': '\\xleftarrow',
  '⇒': '\\xRightarrow', '⇐': '\\xLeftarrow', '↔': '\\xleftrightarrow', '⇔': '\\xLeftrightarrow', '↦': '\\xmapsto',
};

/** Opening fences and the closing one each pairs with; `null`: either. */
export const OPEN_FENCES: Record<string, string> = { '(': ')', '[': ']', '{': '}', '|': '|', '‖': '‖', '⟨': '⟩', '〈': '〉', '⌊': '⌋', '⌈': '⌉' };
export const CLOSE_FENCES = new Set(Object.values(OPEN_FENCES).concat([']', '[']));

/** Matrix environments by the fences round a table. */
export const MATRIX_ENVS: Record<string, string> = { '()': 'pmatrix', '[]': 'bmatrix', '{}': 'Bmatrix', '||': 'vmatrix', '‖‖': 'Vmatrix' };

/** Named entities of MathML documents beyond XML's five, as characters.
 *  An entity not here is left as written. */
export const MATHML_ENTITIES: Record<string, string> = {
  // Greek
  alpha: 'α', beta: 'β', gamma: 'γ', delta: 'δ', epsi: 'ϵ', epsilon: 'ε', epsiv: 'ε', varepsilon: 'ε', zeta: 'ζ', eta: 'η',
  theta: 'θ', thetav: 'ϑ', vartheta: 'ϑ', iota: 'ι', kappa: 'κ', lambda: 'λ', mu: 'μ', nu: 'ν', xi: 'ξ', omicron: 'ο',
  pi: 'π', piv: 'ϖ', varpi: 'ϖ', rho: 'ρ', rhov: 'ϱ', varrho: 'ϱ', sigma: 'σ', sigmav: 'ς', sigmaf: 'ς', varsigma: 'ς',
  tau: 'τ', upsi: 'υ', upsilon: 'υ', phi: 'ϕ', phiv: 'φ', varphi: 'φ', chi: 'χ', psi: 'ψ', omega: 'ω',
  Gamma: 'Γ', Delta: 'Δ', Theta: 'Θ', Lambda: 'Λ', Xi: 'Ξ', Pi: 'Π', Sigma: 'Σ', Upsi: 'Υ', Upsilon: 'Υ', Phi: 'Φ', Psi: 'Ψ', Omega: 'Ω',
  // Invisible operators and spaces
  InvisibleTimes: '\u2062', it: '\u2062', ApplyFunction: '\u2061', af: '\u2061', InvisibleComma: '\u2063', ic: '\u2063',
  nbsp: '\u00a0', NonBreakingSpace: '\u00a0', thinsp: '\u2009', ThinSpace: '\u2009', MediumSpace: '\u205f', ThickSpace: '\u2005',
  VeryThinSpace: '\u200a', ZeroWidthSpace: '\u200b', NegativeThinSpace: '\u200b', NegativeMediumSpace: '\u200b',
  // Operators
  PlusMinus: '±', pm: '±', plusmn: '±', MinusPlus: '∓', mp: '∓', mnplus: '∓', times: '×', divide: '÷', div: '÷', sdot: '⋅',
  middot: '·', centerdot: '·', CenterDot: '·', minus: '−', plus: '+', equals: '=', setminus: '∖', Backslash: '∖',
  compfn: '∘', SmallCircle: '∘', bull: '•', bullet: '•', lowast: '∗', star: '⋆', oplus: '⊕', CirclePlus: '⊕',
  otimes: '⊗', CircleTimes: '⊗', odot: '⊙', cap: '∩', cup: '∪', and: '∧', wedge: '∧', or: '∨', vee: '∨', not: '¬',
  dagger: '†', Dagger: '‡',
  // Relations
  le: '≤', leq: '≤', LessEqual: '≤', ge: '≥', geq: '≥', GreaterEqual: '≥', ne: '≠', NotEqual: '≠', approx: '≈',
  TildeTilde: '≈', equiv: '≡', Congruent: '≡', cong: '≅', TildeFullEqual: '≅', sim: '∼', Tilde: '∼', simeq: '≃',
  prop: '∝', propto: '∝', Proportional: '∝', ll: '≪', gg: '≫', prec: '≺', succ: '≻', perp: '⊥', bottom: '⊥',
  parallel: '∥', par: '∥', mid: '∣', VerticalBar: '∣', sub: '⊂', subset: '⊂', sube: '⊆', subseteq: '⊆', sup: '⊃',
  supset: '⊃', supe: '⊇', supseteq: '⊇', isin: '∈', in: '∈', Element: '∈', isinv: '∈', notin: '∉', NotElement: '∉',
  ni: '∋', ReverseElement: '∋', vdash: '⊢', models: '⊨', lt: '<', gt: '>',
  // Arrows
  rarr: '→', rightarrow: '→', RightArrow: '→', to: '→', srarr: '→', larr: '←', leftarrow: '←', LeftArrow: '←',
  harr: '↔', leftrightarrow: '↔', LeftRightArrow: '↔', rArr: '⇒', Rightarrow: '⇒', Implies: '⇒', DoubleRightArrow: '⇒',
  lArr: '⇐', Leftarrow: '⇐', DoubleLeftArrow: '⇐', hArr: '⇔', iff: '⇔', Leftrightarrow: '⇔', DoubleLeftRightArrow: '⇔',
  map: '↦', mapsto: '↦', RightTeeArrow: '↦', uarr: '↑', uparrow: '↑', darr: '↓', downarrow: '↓',
  longrightarrow: '⟶', LongRightArrow: '⟶', xrarr: '⟶', longleftarrow: '⟵', xlarr: '⟵', Longrightarrow: '⟹', xrArr: '⟹',
  rightleftharpoons: '⇌', Equilibrium: '⇌',
  // Large operators
  sum: '∑', Sum: '∑', prod: '∏', Product: '∏', coprod: '∐', int: '∫', Integral: '∫', iint: '∬', Int: '∬', tint: '∭',
  iiint: '∭', conint: '∮', oint: '∮', ContourIntegral: '∮', xcup: '⋃', bigcup: '⋃', Union: '⋃', xcap: '⋂', bigcap: '⋂',
  Intersection: '⋂',
  // Delimiters
  lang: '⟨', langle: '⟨', LeftAngleBracket: '⟨', rang: '⟩', rangle: '⟩', RightAngleBracket: '⟩', lceil: '⌈', rceil: '⌉',
  LeftCeiling: '⌈', RightCeiling: '⌉', lfloor: '⌊', rfloor: '⌋', LeftFloor: '⌊', RightFloor: '⌋', Vert: '‖', Verbar: '‖',
  DoubleVerticalBar: '‖', vert: '|', verbar: '|', lbrace: '{', lcub: '{', rbrace: '}', rcub: '}', lpar: '(', rpar: ')',
  lsqb: '[', lbrack: '[', rsqb: ']', rbrack: ']', comma: ',', period: '.', colon: ':', semi: ';', excl: '!', sol: '/',
  // Dots and misc
  hellip: '…', mldr: '…', ctdot: '⋯', cdots: '⋯', ctdots: '⋯', vellip: '⋮', vdots: '⋮', dtdot: '⋱', ddots: '⋱',
  forall: '∀', ForAll: '∀', exist: '∃', exists: '∃', Exists: '∃', nexist: '∄', part: '∂', partial: '∂', PartialD: '∂',
  nabla: '∇', Del: '∇', infin: '∞', infty: '∞', empty: '∅', emptyset: '∅', varnothing: '∅', emptyv: '∅', aleph: 'ℵ',
  hbar: 'ℏ', planck: 'ℏ', plankv: 'ℏ', ell: 'ℓ', Re: 'ℜ', real: 'ℜ', Im: 'ℑ', image: 'ℑ', weierp: '℘', angle: '∠', ang: '∠',
  there4: '∴', therefore: '∴', Therefore: '∴', because: '∵', becaus: '∵', Because: '∵', deg: '°', prime: '′', Prime: '″',
  tprime: '‴', check: '✓', checkmark: '✓', ndash: '–', mdash: '—', top: '⊤',
  reals: 'ℝ', Ropf: 'ℝ', naturals: 'ℕ', Nopf: 'ℕ', integers: 'ℤ', Zopf: 'ℤ', rationals: 'ℚ', Qopf: 'ℚ',
  complexes: 'ℂ', Copf: 'ℂ', primes: 'ℙ', Popf: 'ℙ', quaternions: 'ℍ', Hopf: 'ℍ',
  DifferentialD: 'ⅆ', dd: 'ⅆ', ExponentialE: 'ⅇ', ee: 'ⅇ', exponentiale: 'ⅇ', ImaginaryI: 'ⅈ', ii: 'ⅈ',
  // Accents
  OverBar: '¯', macr: '¯', strns: '¯', UnderBar: '_', lowbar: '_', Hat: '^', circ: 'ˆ', tilde: '˜', DiacriticalTilde: '˜',
  dot: '˙', DiacriticalDot: '˙', die: '¨', Dot: '¨', uml: '¨', breve: '˘', Breve: '˘', caron: 'ˇ', Hacek: 'ˇ',
  acute: '´', DiacriticalAcute: '´', grave: '`', DiacriticalGrave: '`', OverBrace: '⏞', UnderBrace: '⏟',
  OverParenthesis: '⏜', UnderParenthesis: '⏝', vec: '\u20d7',
};

/** Decode the MathML named entities of `xml` that XML does not know (its
 *  own five, numeric references and unknown names are left for the XML
 *  reader). */
export function decodeMathEntities(xml: string): string {
  if (!xml.includes('&')) return xml;
  return xml.replace(/&([A-Za-z][A-Za-z0-9]*);/g, (m, name: string) => {
    if (name === 'amp' || name === 'lt' || name === 'gt' || name === 'quot' || name === 'apos') return m;
    return MATHML_ENTITIES[name] ?? m;
  });
}

/** The letter (or digit) behind a character of the Mathematical
 *  Alphanumeric Symbols block, and its MathML variant: `𝐱` is bold `x`. */
export function alphanumeric(ch: string): { letter: string; variant: string } | undefined {
  const cp = ch.codePointAt(0)!;
  if (cp < 0x1d400 || cp > 0x1d7ff) return undefined;
  if (cp >= 0x1d7ce) {
    const DIGITS: [number, string][] = [[0x1d7ce, 'bold'], [0x1d7d8, 'double-struck'], [0x1d7e2, 'sans-serif'], [0x1d7ec, 'bold-sans-serif'], [0x1d7f6, 'monospace']];
    for (const [base, variant] of DIGITS) if (cp >= base && cp < base + 10) return { letter: String(cp - base), variant };
    return undefined;
  }
  const LETTERS = ['bold', 'italic', 'bold-italic', 'script', 'bold-script', 'fraktur', 'double-struck', 'bold-fraktur', 'sans-serif', 'bold-sans-serif', 'sans-serif-italic', 'sans-serif-bold-italic', 'monospace'];
  const index = Math.floor((cp - 0x1d400) / 52);
  const variant = LETTERS[index];
  if (!variant) return undefined;
  const k = (cp - 0x1d400) % 52;
  return { letter: String.fromCharCode(k < 26 ? 65 + k : 97 + k - 26), variant };
}

/** The TeX command that sets a MathML `mathvariant`; `undefined` for the
 *  default (`italic` on one letter, `normal` on several). */
export const VARIANT_TEX: Record<string, string> = {
  normal: '\\mathrm', bold: '\\mathbf', italic: '\\mathit', 'bold-italic': '\\boldsymbol', 'double-struck': '\\mathbb',
  script: '\\mathcal', 'bold-script': '\\boldsymbol{\\mathcal', fraktur: '\\mathfrak', 'bold-fraktur': '\\boldsymbol{\\mathfrak',
  'sans-serif': '\\mathsf', 'bold-sans-serif': '\\boldsymbol{\\mathsf', 'sans-serif-italic': '\\mathsf',
  'sans-serif-bold-italic': '\\boldsymbol{\\mathsf', monospace: '\\mathtt',
};

/** `body` in `variant`: `\mathbf{x}`, `\boldsymbol{\mathcal{F}}`. */
export function withVariant(variant: string | undefined, body: string): string {
  if (!variant) return body;
  const cmd = VARIANT_TEX[variant];
  if (!cmd) return body;
  // Bold Greek and symbols need \boldsymbol: \mathbf sets Latin only.
  if (cmd === '\\mathbf' && /^\\[A-Za-z]+$/.test(body)) return `\\boldsymbol{${body}}`;
  // A command on a symbol MathJax cannot set in that alphabet (\mathbb
  // on \alpha) is left plain.
  if (cmd !== '\\mathrm' && cmd !== '\\mathbf' && cmd !== '\\boldsymbol' && /^\\[A-Za-z]+$/.test(body)) return body;
  return cmd.includes('{') ? `${cmd}{${body}}}` : `${cmd}{${body}}`;
}
