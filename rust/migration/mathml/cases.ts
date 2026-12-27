// Writes `cases.json`: the text that 1.x makes of formulas in MathML, whole
// and damaged, what it reports of them, and where some units of the new text
// come from. `markup/rewrite/mathml.rs` compares them.
// `bun migration/mathml/cases.ts [SEED COUNT FILE]`.
import { writeFileSync } from 'node:fs';
import { applyMathMLInput } from '../../../packages/postext/src/math/mathmlInput/pass.ts';
import { CHAR_TEX, MATHML_ENTITIES, OVER_ACCENTS, UNDER_ACCENTS, EXTENSIBLE_ARROWS } from '../../../packages/postext/src/math/mathmlInput/symbols.ts';

let state = Number(process.argv[2] ?? 7);
const count = Number(process.argv[3] ?? 260);
const file = process.argv[4] ?? new URL('cases.json', import.meta.url).pathname;
const rnd = (n: number): number => { state = (Math.imul(state, 1664525) + 1013904223) >>> 0; return Math.floor((state / 2 ** 32) * n); };
const pick = <T>(list: readonly T[]): T => list[rnd(list.length)]!;
const chance = (percent: number): boolean => rnd(100) < percent;
const xml = (s: string): string => s.replace(/&/g, '&amp;').replace(/</g, '&lt;');

const SIGNS = Object.keys(CHAR_TEX).map(xml), NAMES = Object.keys(MATHML_ENTITIES);
const FUNCS = ['sin', 'lim', 'max', 'mod', 'Pr', 'rank', 'liminf', 'det', 'xyz', 'x1', 'ab'];
const VARIANTS = ['normal', 'bold', 'italic', 'bold-italic', 'double-struck', 'script', 'bold-script', 'fraktur', 'bold-fraktur', 'sans-serif', 'bold-sans-serif', 'monospace', 'initial', ''];
const CONTENT = ['apply', 'ci', 'cn', 'csymbol', 'piecewise', 'lambda', 'matrixrow'];
const UNKNOWN = ['mstack', 'mlongdiv', 'msline', 'mglyph', 'mfoo', 'div', 'none', 'maligngroup'];
const LARGE = ['∑', '∏', '∫', '⋃', 'lim', 'max', 'argmax'];
const ACCENTS = [...Object.keys(OVER_ACCENTS), ...Object.keys(UNDER_ACCENTS)].map(xml);
const FENCES = [['(', ')'], ['[', ']'], ['{', '}'], ['|', '|'], ['‖', '‖'], ['⟨', '⟩'], ['⌊', '⌋'], ['[', '['], ['(', ']'], ['{', '']] as const;
const WIDTHS = ['1em', '0.5em', '-3pt', '.2em', '2ex', '1cm', 'thinmathspace', '0', ' 4mu ', '20px', '1.em', '', '2em', '0.27em', '-0.167em'];

const attrs = (list: [string, readonly string[], number][]): string => list.map(([k, values, p]) => (chance(p) ? ` ${pick(['', '', '', 'm:'])}${k}=${chance(85) ? `"${pick(values)}"` : `'${pick(values)}'`}` : '')).join('');
const el = (name: string, body: string, more = ''): string => (body === '' && chance(50) ? `<${name}${more}/>` : `<${name}${more}>${body}</${name}>`);
const token = (): string => {
  const variant = attrs([['mathvariant', VARIANTS, 12], ['mathcolor', ['red', '#f00', '#12abEF', 'rgb(1,2,3)', '#1234'], 5], ['id', ['q'], 2]]);
  switch (rnd(14)) {
    case 0: case 1: case 2: case 3: return el('mi', pick(['x', 'y', 'n', 'A', 'α', 'Γ', 'Ω', 'ℝ', '𝐱', '𝔸', '𝟛', '𝛂', ' z ', '&beta;', '&epsi;', 'é', '漢', '', '∞', 'dx']), variant);
    case 4: case 5: return el('mn', pick(['1', '0,5', '1,000,000', '3.14', '12', '½', '2 000', '&#x32;', '&#51;', '𝟏']), variant);
    case 6: return el('mi', pick(FUNCS), variant);
    case 7: return el('mo', pick(FUNCS));
    case 8: return el('mo', pick(SIGNS), attrs([['stretchy', ['true', 'false'], 10]]));
    case 9: return el('mo', `&${pick(NAMES)};`);
    case 10: return el('mo', pick(['+', '=', ',', '-', '&#x2062;', '&ApplyFunction;', '||', ':=', '...', '/', '&amp;', '&lt;', '&unknown;']));
    case 11: return el('mtext', pick(['if ', ' and', 'a_b {c} 5% $x$ #1 &amp; \\d', ' ', '\u00a0', '', 'one\n  two', 'un<mi>x</mi> so', '  otherwise  ', 'é漢']));
    case 12: return el('ms', pick(['str', 'a"b']), attrs([['lquote', ['«', ''], 30], ['rquote', ['»'], 30]]));
    default: return el('mspace', '', attrs([['width', WIDTHS, 85], ['linebreak', ['newline', 'auto'], 10]]));
  }
};
const mo = (s: string, more = ''): string => el('mo', s, more);
const several = (depth: number, n: number): string => Array.from({ length: n }, () => piece(depth)).join(pick(['', '', '\n  ', ' ']));
const cell = (depth: number): string => el('mtd', several(depth, rnd(3)));
const table = (depth: number): string => {
  const columns = 1 + rnd(3);
  const rows = Array.from({ length: 1 + rnd(3) }, () => {
    const labelled = chance(18);
    const cells = Array.from({ length: columns - (chance(10) ? 1 : 0) }, () => cell(depth)).join('');
    return el(labelled ? 'mlabeledtr' : 'mtr', (labelled ? el('mtd', el('mtext', pick(['(1)', '2.a', '()', '(a) b']))) : '') + cells, attrs([['id', ['eq:r', 'r2'], 8]]));
  });
  return el('mtable', rows.join(''), attrs([['columnalign', ['left', 'right left', 'right left right left', 'center', 'right  center', 'left right', ''], 60]]));
};
const piece = (depth: number): string => {
  if (depth <= 0 || chance(38)) return token();
  const d = depth - 1;
  const kid = (): string => piece(d);
  switch (rnd(26)) {
    case 0: case 1: return el('mrow', several(d, rnd(4)));
    case 2: case 3: return el('mfrac', kid() + (chance(95) ? kid() : ''), attrs([['linethickness', ['0', '0px', '2', ' 0.0em', 'medium', '-0'], 20], ['bevelled', ['true', 'false'], 10]]));
    case 4: return el('msqrt', several(d, 1 + rnd(2)));
    case 5: return el('mroot', kid() + kid());
    case 6: return el('msub', kid() + kid());
    case 7: return el('msup', kid() + (chance(25) ? el(pick(['mo', 'mi']), pick(["'", '′', '″', '′′', '&prime;', '‴'])) : kid()));
    case 8: return el('msubsup', kid() + kid() + (chance(25) ? mo('′') : kid()));
    case 9: case 10: return el(pick(['munder', 'mover', 'munderover']), (chance(60) ? el(pick(['mo', 'mi']), pick(LARGE)) : chance(40) ? mo(pick(Object.keys(EXTENSIBLE_ARROWS))) : kid()) + kid() + (chance(60) ? kid() : ''));
    case 11: case 12: { const accent = chance(20) ? el('mrow', mo(pick(ACCENTS))) : mo(pick(ACCENTS)); const kind = pick(['mover', 'munder', 'munderover']); return el(kind, kid() + accent + (kind === 'munderover' ? (chance(50) ? mo(pick(ACCENTS)) : kid()) : ''), attrs([['accent', ['true'], 40]])); }
    case 13: case 14: case 15: { const [a, b] = pick(FENCES); const inner = chance(25) ? table(d) : chance(20) ? el('mfrac', kid() + kid(), ' linethickness="0"') : several(d, 1 + rnd(2)); return el('mrow', mo(a, attrs([['stretchy', ['true', 'false'], 15], ['minsize', ['2em'], 5]])) + inner + (b ? mo(b, attrs([['stretchy', ['true', 'false'], 10]])) : '')); }
    case 16: return table(d);
    case 17: return el('mfenced', chance(25) ? table(d) : several(d, rnd(4)), attrs([['open', ['[', '{', '|', '', '⟨', '||'], 40], ['close', [']', '}', '|', '', '⟩', '||'], 40], ['separators', [';', ', ;', '', '|'], 30]]));
    case 18: return el('mmultiscripts', kid() + several(d, rnd(3)) + (chance(60) ? `<mprescripts/>${several(d, rnd(4))}` : '') + (chance(20) ? '<none/>' : ''));
    case 19: return el(pick(['mstyle', 'mpadded']), several(d, 1 + rnd(2)), attrs([['displaystyle', ['true', 'false'], 30], ['mathvariant', VARIANTS, 30], ['mathcolor', ['blue', '#0a0'], 20]]));
    case 20: return el('menclose', several(d, 1 + rnd(2)), attrs([['notation', ['box', 'updiagonalstrike', 'updiagonalstrike downdiagonalstrike', 'downdiagonalstrike', 'radical', 'top', 'bottom', 'top bottom', 'circle', 'longdiv', ''], 85]]));
    case 21: return el('maction', several(d, rnd(3)), attrs([['selection', ['1', '2', '9', 'x', '0', ' 2a'], 60]]));
    case 22: { const encoding = pick(['application/x-tex', 'TeX', ' LaTeX ', 'text/plain', 'StarMath 5.0']); return el('semantics', (chance(20) ? el('apply', '<plus/><ci>x</ci>') : kid()) + (chance(60) ? el('annotation', pick(['x^2', '{\\displaystyle a+b}', '{\\displaystyle {a}+b}', '', 'a % note\n + b', '\\begin{align}a&amp;=b\\end{align}', '\\label{in} y']), ` encoding="${encoding}"`) : '') + (chance(30) ? el('annotation-xml', kid(), ` encoding="${pick(['MathML-Presentation', 'MathML-Content'])}"`) : '')); }
    case 23: return el(pick(CONTENT), several(d, rnd(3)));
    case 24: return el(pick(UNKNOWN), several(d, rnd(2)));
    default: return `<!-- ${pick(['note', '<mi>', '--'])} -->${kid()}${chance(30) ? '<![CDATA[x<y]]>' : ''}${chance(20) ? '<?pi x?>' : ''}`;
  }
};
const formula = (): string => {
  const prefix = chance(12) ? pick(['mml:', 'm:', 'a.b-c:']) : '';
  const body = chance(20) ? table(3) : several(4, 1 + rnd(4));
  const head = attrs([['xmlns', ['http://www.w3.org/1998/Math/MathML'], 20], ['display', ['block', 'inline'], 55], ['mode', ['display'], 4], ['id', ['eq:e', ' s ', ''], 25]]);
  const whole = `<math${head}>${pick(['', '\n'])}${body}${pick(['', '\n'])}</math>`;
  return prefix ? whole.replace(/<(\/?)([a-z])/g, `<$1${prefix}$2`) : whole;
};
const damaged = (s: string): string => {
  for (let n = 1 + rnd(3); n > 0; n--) {
    const at = rnd(s.length);
    switch (rnd(7)) {
      case 0: s = s.slice(0, at) + s.slice(at + 1 + rnd(6)); break;
      case 1: s = s.slice(0, at) + pick(['<', '>', '&', '"', '/', '`', '\\', '$', '\n', '\n\n', '=', '</mrow>', '<mrow>', '</math>', '<math>', '&#x110000;', '&#xD835;', '&#9;', '\u00a0', '\u0085', '\ufeff', '😀']) + s.slice(at); break;
      case 2: s = s.slice(0, at); break;
      case 3: { const to = Math.min(s.length, at + rnd(30)); s = s.slice(0, to) + s.slice(at, to) + s.slice(to); break; }
      case 4: s = s.replace(/<\/m\w+>/, pick(['', '</mfoo>', '</ mi>', '</MI>'])); break;
      case 5: s = s.replace(/"/, pick(['', "'", '<'])); break;
      default: s = s.replace(/>/, pick(['', ' >', '/>', '\n>']));
    }
  }
  return s;
};
const before = ['', '', 'Text ', '- ', '> ', '\n', '  ', '😀 é ', '`a` ', '\\', '```\n', '~~~~\nx\n~~~\n~~~~\n', '`', '$a$', '| '];
const after = ['', '', ' more.', '\n', '\n\nMore.\n', ' ', '`', '\n```\n', ', and ', ' |', '\u00a0\n'];
const hand = [
  '<math/>', '<math />x', '<math></math>', 'mathematics <mathx> math </math>', '<math', '<math>', '<math ', 'a <mml:math>x</math> b', '<m:math><m:mi>x</m:mi></m:math>', '<1:math>x</1:math>',
  '`<math><mi>x</mi></math>` and `` <math> ` </math> `` ` <math><mi>x</mi></math>', '\\<math><mi>x</mi></math>', '```\n<math><mi>x</mi></math>\n```\n<math><mi>y</mi></math>',
  '<math><mi>x</mi></math><math><mi>y</mi></math>', 'A\n<math display="block">\n\n<mi>x</mi>\n\n</math>  \nB <math display="block"><mi>q</mi></math>.', '<math><mi>a</mi></math\n > c',
  '<math><mtext>:gls{x} [a](b) *c*</mtext></math>', `<math>${'<mrow>'.repeat(120)}<mi>x</mi>${'</mrow>'.repeat(120)}</math>`, '<math alttext="a > b"><mi>x</mi></math>', '<math alttext="a / > b"><mi>x</mi></math>',
  '<math><mover><mi>x</mi><mo>¯</mo></mover><munder><mi>xy</mi><mo>_</mo></munder></math>', '<math><mi>x</mi></math> <math><apply/></math> <math><apply><ci>x</ci></apply></math> <math><mfoo/></math>',
  '<math display="block"><semantics><mi>x</mi><annotation encoding="TeX">\\begin{align}a\\label{q}\\end{align}</annotation></semantics></math>', 'In <math><semantics><mi>x</mi><annotation encoding="TeX">\\begin{align*}a \\label{q}  \\tag{3}\\end{align*} \\tag{a{b}}</annotation></semantics></math>.',
];
// 1.x stops at a number beyond Unicode. Half of a pair is U+FFFD here.
const safely = (text: string) => { try { return applyMathMLInput(text); } catch (e) { return String(e); } };
const cases: unknown[] = [];
let stopped = 0;
const add = (written: string): void => {
  const text = written.toWellFormed();
  const made = safely(text);
  if (typeof made === 'string') { stopped++; return; }
  const made2 = made ?? { text, issues: [], toOriginal: (n: number) => n };
  const step = Math.max(1, Math.floor(made2.text.length / 6));
  const units: [number, number][] = [];
  for (let n = 0; n < made2.text.length; n += step) units.push([n, made2.toOriginal(n)]);
  cases.push({ text, ...(made2.text === text ? {} : { made: made2.text, units }), ...(made2.issues.length ? { issues: made2.issues.map((i) => [i.problem, i.name, i.tex ?? null, i.sourceStart, i.sourceEnd]) } : {}) });
};
hand.forEach(add);
while (cases.length < count) {
  let text = pick(before);
  for (let n = 1 + rnd(2); n > 0; n--) { const f = formula(); if (f.length > 1500) continue; text += (chance(45) ? damaged(f) : f) + pick(after); }
  add(text);
}
writeFileSync(file, `[\n${cases.map((c) => JSON.stringify(c, (_, v) => (typeof v === 'string' ? v.toWellFormed() : v))).join(',\n')}\n]\n`);
console.log(cases.length, 'cases,', stopped, 'that stop 1.x');
