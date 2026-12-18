import { describe, it, expect, beforeAll } from 'vitest';
import { buildDocument } from '../../pipeline/build.js';
import { createMeasurementCache } from '../../measure/index.js';
import { initMathEngine } from '../../math/index.js';
import { mathMLToTex, applyMathMLInput, hasMathMLInput } from '../../math/mathmlInput/index.js';
import { parseMarkdownWithIssues } from '../../parse/index.js';
import { collectContentWarnings } from '../../pipeline/contentWarnings.js';
import { codeParseOptions } from '../../pipeline/code/codeBlocks.js';
import { resolveAllConfig } from '../../pipeline/config.js';
import { stripConfigDefaults } from '../../defaults/index.js';
import { migrateConfig, pinLegacyMathML, CONFIG_VERSION } from '../../bundle/index.js';
import type { PostextConfig, VDTDocument } from '../../index.js';

// MathML input (#2105): `<math>` elements in the Markdown read as TeX.

class StubCtx {
  font = '';
  measureText(s: string): { width: number } {
    return { width: s.length * 7 };
  }
}
(globalThis as unknown as { OffscreenCanvas: unknown }).OffscreenCanvas = class {
  getContext(): StubCtx {
    return new StubCtx();
  }
};

beforeAll(async () => {
  await initMathEngine();
}, 60_000);

const tex = (xml: string): string => {
  const r = mathMLToTex(xml);
  if (!r.ok) throw new Error(r.reason);
  return r.tex;
};

describe('mathMLToTex: tokens', () => {
  it('maps Greek letters, operators, functions and variants', () => {
    expect(tex('<math><mi>α</mi><mo>≤</mo><mi>&beta;</mi></math>')).toBe('\\alpha\\le\\beta');
    expect(tex('<math><mi>sin</mi><mi>x</mi></math>')).toBe('\\sin x');
    expect(tex('<math><mi>xyz</mi></math>')).toBe('\\mathrm{xyz}');
    expect(tex('<math><mi mathvariant="double-struck">R</mi><mi mathvariant="bold">v</mi><mi mathvariant="normal">d</mi></math>')).toBe('\\mathbb{R}\\mathbf{v}\\mathrm{d}');
    expect(tex('<math><mi>𝐱</mi><mi>ℝ</mi></math>')).toBe('\\mathbf{x}\\mathbb{R}');
    expect(tex('<math><mi mathvariant="bold">α</mi></math>')).toBe('\\boldsymbol{\\alpha}');
  });

  it('drops invisible operators and reads MathML entities', () => {
    expect(tex('<math><mi>f</mi><mo>&ApplyFunction;</mo><mo>(</mo><mi>x</mi><mo>)</mo><mo>&InvisibleTimes;</mo><mi>y</mi></math>')).toBe('f(x)y');
    expect(tex('<math><mo>&PlusMinus;</mo><mo>&#x2212;</mo><mo>&lt;</mo></math>')).toBe('\\pm-<');
  });

  it('writes text, spaces and TeX special characters', () => {
    expect(tex('<math><mtext>if </mtext><mi>x</mi></math>')).toBe('\\text{if }x');
    expect(tex('<math><mtext>50% &amp; {x}</mtext></math>')).toBe('\\text{50\\% \\& \\{x\\}}');
    expect(tex('<math><mi>a</mi><mspace width="1em"/><mi>b</mi><mspace width="0.167em"/><mi>c</mi></math>')).toBe('a\\quad b\\,c');
    expect(tex('<math><mi>%</mi><mi>#</mi></math>')).toBe('\\%\\#');
  });
});

describe('mathMLToTex: layout', () => {
  it('converts scripts, fractions and radicals', () => {
    expect(tex('<math><mfrac><mi>a</mi><mi>b</mi></mfrac><mo>+</mo><msup><mi>x</mi><mn>2</mn></msup></math>')).toBe('\\frac{a}{b}+x^2');
    expect(tex('<math><msubsup><mi>x</mi><mi>i</mi><mrow><mi>n</mi><mo>+</mo><mn>1</mn></mrow></msubsup></math>')).toBe('x_i^{n+1}');
    expect(tex('<math><msqrt><mi>x</mi></msqrt><mroot><mi>y</mi><mn>3</mn></mroot></math>')).toBe('\\sqrt{x}\\sqrt[3]{y}');
    expect(tex('<math><mfrac bevelled="true"><mn>1</mn><mn>2</mn></mfrac></math>')).toBe('1/2');
    expect(tex('<math><msup><mi>f</mi><mo>′</mo></msup><mo>(</mo><mi>x</mi><mo>)</mo></math>')).toBe("f'(x)");
    expect(tex('<math><msup><mrow><mo>(</mo><mi>a</mi><mo>+</mo><mi>b</mi><mo>)</mo></mrow><mn>2</mn></msup></math>')).toBe('{(a+b)}^2');
  });

  it('sets limits, accents, braces and words over arrows', () => {
    expect(tex('<math><munderover><mo>∑</mo><mrow><mi>i</mi><mo>=</mo><mn>1</mn></mrow><mi>n</mi></munderover><msub><mi>a</mi><mi>i</mi></msub></math>')).toBe('\\sum_{i=1}^n a_i');
    expect(tex('<math><munder><mi>lim</mi><mrow><mi>x</mi><mo>→</mo><mn>0</mn></mrow></munder></math>')).toBe('\\lim_{x\\to 0}');
    expect(tex('<math><mover><mi>v</mi><mo>→</mo></mover><mover accent="true"><mrow><mi>a</mi><mi>b</mi></mrow><mo>¯</mo></mover><mover><mi>x</mi><mo>^</mo></mover></math>')).toBe('\\vec{v}\\overline{ab}\\hat{x}');
    expect(tex('<math><munder><mrow><mi>a</mi><mo>+</mo><mi>b</mi></mrow><mo>⏟</mo></munder></math>')).toBe('\\underbrace{a+b}');
    expect(tex('<math><mover><mo>→</mo><mtext>heat</mtext></mover></math>')).toBe('\\xrightarrow{\\text{heat}}');
    expect(tex('<math><mover><mi>A</mi><mi>B</mi></mover></math>')).toBe('\\overset{B}{A}');
  });

  it('stretches fences round a tall middle and keeps plain ones', () => {
    expect(tex('<math><mrow><mo>(</mo><mfrac><mi>a</mi><mi>b</mi></mfrac><mo>)</mo></mrow></math>')).toBe('\\left( \\frac{a}{b} \\right)');
    expect(tex('<math><mrow><mo>|</mo><mi>x</mi><mo>|</mo></mrow></math>')).toBe('|x|');
    expect(tex('<math><mrow><mo stretchy="true">[</mo><mi>x</mi><mo stretchy="true">]</mo></mrow></math>')).toBe('\\left[ x \\right]');
    expect(tex('<math><mfenced><mi>a</mi><mi>b</mi></mfenced></math>')).toBe('(a,b)');
    expect(tex('<math><mrow><mo>(</mo><mfrac linethickness="0"><mi>n</mi><mi>k</mi></mfrac><mo>)</mo></mrow></math>')).toBe('\\binom{n}{k}');
  });

  it('writes matrices, cases and equation systems', () => {
    const cell = (x: string) => `<mtd><mn>${x}</mn></mtd>`;
    expect(tex(`<math><mrow><mo>[</mo><mtable><mtr>${cell('1')}${cell('2')}</mtr><mtr>${cell('3')}${cell('4')}</mtr></mtable><mo>]</mo></mrow></math>`)).toBe('\\begin{bmatrix} 1 & 2 \\\\ 3 & 4 \\end{bmatrix}');
    expect(tex('<math><mrow><mo>{</mo><mtable columnalign="left left"><mtr><mtd><mi>x</mi></mtd><mtd><mi>y</mi></mtd></mtr></mtable></mrow></math>')).toBe('\\begin{cases} x & y \\end{cases}');
    expect(tex('<math><mtable columnalign="right left"><mtr><mtd><mi>x</mi></mtd><mtd><mo>=</mo><mn>1</mn></mtd></mtr></mtable></math>')).toBe('\\begin{aligned} x & =1 \\end{aligned}');
    expect(tex('<math><mtable columnalign="left right"><mtr><mtd><mi>x</mi></mtd><mtd><mn>1</mn></mtd></mtr></mtable></math>')).toBe('\\begin{array}{lr} x & 1 \\end{array}');
  });

  it('numbers the rows of a displayed table with labels', () => {
    const r = mathMLToTex('<math display="block"><mtable columnalign="right left"><mtr id="eq:a"><mtd><mi>a</mi></mtd><mtd><mo>=</mo><mi>b</mi></mtd></mtr><mlabeledtr><mtd><mtext>(2)</mtext></mtd><mtd><mi>c</mi></mtd><mtd><mo>=</mo><mi>d</mi></mtd></mlabeledtr></mtable></math>');
    expect(r.ok && r.tex).toBe('\\begin{align} a & =b \\label{eq:a} \\\\ c & =d \\tag{2} \\end{align}');
  });

  it('reads styles, enclosures, multiscripts and prefixed names', () => {
    expect(tex('<math><mstyle mathcolor="#c00"><mi>z</mi></mstyle><menclose notation="box"><mi>y</mi></menclose><menclose notation="updiagonalstrike"><mi>w</mi></menclose></math>')).toBe('\\textcolor[HTML]{CC0000}{z}\\boxed{y}\\cancel{w}');
    expect(tex('<math><mmultiscripts><mi>C</mi><mprescripts/><mn>6</mn><mn>14</mn></mmultiscripts></math>')).toBe('{}_6^{14}C');
    expect(tex('<mml:math xmlns:mml="http://www.w3.org/1998/Math/MathML"><mml:msqrt><mml:mi>x</mml:mi></mml:msqrt></mml:math>')).toBe('\\sqrt{x}');
    expect(tex('<math><mstyle displaystyle="true"><mfrac><mn>1</mn><mn>2</mn></mfrac></mstyle></math>')).toBe('{\\displaystyle \\frac{1}{2}}');
  });

  it('takes a TeX annotation as written, without Wikipedia\'s displaystyle wrapper', () => {
    expect(tex('<math><semantics><mrow><mi>E</mi></mrow><annotation encoding="application/x-tex">{\\displaystyle E=mc^{2}}</annotation></semantics></math>')).toBe('E=mc^{2}');
    expect(tex('<math><semantics><mi>x</mi><annotation encoding="TeX">\\alpha % a comment\n+ 1</annotation></semantics></math>')).toBe('\\alpha + 1');
  });

  it('notes Content MathML and elements it does not know', () => {
    const content = mathMLToTex('<math><apply><plus/><ci>x</ci><cn>1</cn></apply></math>');
    expect(content.ok && content.notes).toEqual([{ problem: 'contentOnly', name: 'apply' }]);
    const unknown = mathMLToTex('<math><mi>x</mi><mfoo><mi>y</mi></mfoo></math>');
    expect(unknown.ok && unknown.tex).toBe('xy');
    expect(unknown.ok && unknown.notes).toEqual([{ problem: 'element', name: 'mfoo' }]);
    const division = mathMLToTex('<math><mlongdiv><mn>3</mn><mn>1</mn><mn>3</mn></mlongdiv><mglyph src="a.png" alt="a"/></math>');
    expect(division.ok && division.tex).toBe('313');
    expect(division.ok && division.notes).toEqual([{ problem: 'element', name: 'mlongdiv' }, { problem: 'element', name: 'mglyph' }]);
    const pres = mathMLToTex('<math><semantics><apply><plus/><ci>x</ci></apply><annotation-xml encoding="MathML-Presentation"><mi>x</mi><mo>+</mo></annotation-xml></semantics></math>');
    expect(pres.ok && pres.tex).toBe('x+');
  });

  it('refuses markup that is not well-formed', () => {
    expect(mathMLToTex('<math><mi>x</mi><mrow><mi>y</mi></math>')).toEqual({ ok: false, reason: '</math> closes <mrow>' });
  });
});

describe('applyMathMLInput', () => {
  it('finds <math> quickly', () => {
    expect(hasMathMLInput('a <math><mi>x</mi></math>')).toBe(true);
    expect(hasMathMLInput('a <mml:math>')).toBe(true);
    expect(hasMathMLInput('mathematics <mathx> math')).toBe(false);
  });

  it('writes inline and displayed formulas, and leaves code alone', () => {
    const md = 'Text <math><mi>x</mi></math> and `<math>code</math>`.\n\n```\n<math><mi>z</mi></math>\n```\n\n<math display="block" id="eq:a">\n  <mi>a</mi><mo>=</mo><mi>b</mi>\n</math>\n\nEnd <math display="block"><mi>q</mi></math> here.';
    const r = applyMathMLInput(md)!;
    expect(r.text).toBe('Text $x$ and `<math>code</math>`.\n\n```\n<math><mi>z</mi></math>\n```\n\n$$a=b \\label{eq:a}$$\n\nEnd $\\displaystyle q$ here.');
    expect(r.count).toBe(3);
    // Offsets go back to the element as written.
    expect(r.toOriginal(r.text.indexOf('$$'))).toBe(md.indexOf('<math display'));
    expect(r.toOriginal(r.text.indexOf(' and'))).toBe(md.indexOf(' and'));
  });

  it('keeps markup it cannot read, and reports it', () => {
    const r = applyMathMLInput('A <math><mi>x</mrow></math> b <math><mi>y</mi>')!;
    expect(r.text).toBe('A <math><mi>x</mrow></math> b <math><mi>y</mi>');
    expect(r.issues.map((i) => i.problem)).toEqual(['mathmlInvalid', 'mathmlInvalid']);
  });
});

const pt = (value: number) => ({ value, unit: 'pt' as const });
const PAGE: PostextConfig = {
  page: { width: pt(400), height: pt(500), margins: { top: pt(20), bottom: pt(20), left: pt(20), right: pt(20) } },
  headings: { levels: [] },
};
const build = (markdown: string, config: PostextConfig = PAGE): VDTDocument => buildDocument({ markdown }, config, createMeasurementCache());

describe('MathML in a document', () => {
  it('parses as the TeX it stands for, with source offsets in the Markdown', () => {
    const md = 'Area <math><mi>π</mi><msup><mi>r</mi><mn>2</mn></msup></math> here.';
    const { blocks } = parseMarkdownWithIssues(md, { mathml: true });
    const p = blocks[0]!;
    const math = p.spans.find((s) => s.math)!;
    expect(math.math!.tex).toBe('\\pi r^2');
    expect(p.sourceEnd).toBe(md.length);
    expect(parseMarkdownWithIssues(md).blocks[0]!.spans.some((s) => s.math)).toBe(false);
  });

  it('builds a display formula as wide as the TeX one, numbered by its id', () => {
    const fromMathML = build('<math display="block" id="eq:e"><msup><mi>e</mi><mrow><mi>i</mi><mi>π</mi></mrow></msup><mo>+</mo><mn>1</mn><mo>=</mo><mn>0</mn></math>\n\nSee \\eqref{eq:e}.');
    const fromTex = build('$$e^{i\\pi}+1=0 \\label{eq:e}$$\n\nSee \\eqref{eq:e}.');
    const width = (d: VDTDocument) => d.pages[0]!.columns[0]!.blocks.find((b) => b.mathRender)!.mathRender!.widthPx;
    expect(width(fromMathML)).toBeCloseTo(width(fromTex), 3);
  });

  it('keeps the comma inside a number unspaced', () => {
    expect(mathMLToTex('<math><mn>0,6827</mn><mo>,</mo><mn>1</mn></math>')).toMatchObject({ tex: '0{,}6827,1' });
  });

  it('numbers an aligned table by the id of its <math>', () => {
    const md = '<mml:math display="block" id="eq:rule"><mml:mtable columnalign="right left"><mml:mtr><mml:mtd><mml:mi>a</mml:mi></mml:mtd><mml:mtd><mml:mo>=</mml:mo><mml:mn>1</mml:mn></mml:mtd></mml:mtr></mml:mtable></mml:math>';
    expect(applyMathMLInput(md)!.text).toBe('$$\\begin{aligned} a & =1 \\end{aligned} \\label{eq:rule}$$');
  });

  it('reads the same text again when the option changes (parse cache)', () => {
    const md = 'Cache <math><mi>z</mi></math> key.';
    expect(parseMarkdownWithIssues(md).blocks[0]!.spans.some((s) => s.math)).toBe(false);
    expect(parseMarkdownWithIssues(md, { mathml: true }).blocks[0]!.spans.some((s) => s.math)).toBe(true);
    expect(parseMarkdownWithIssues(md).blocks[0]!.spans.some((s) => s.math)).toBe(false);
  });

  it('anchors the formula at its id, so a reference to it resolves', () => {
    const md = 'Text.\n\n<math display="block" id="eq:e"><mi>e</mi></math>\n\nSee \\eqref{eq:e}.';
    const { blocks } = parseMarkdownWithIssues(md, { mathml: true });
    const display = blocks.find((b) => b.type === 'mathDisplay')!;
    expect(display.anchorMarks?.map((m) => m.anchorId)).toEqual(['eq:e']);
    expect(display.anchorMarks![0]!.sourceStart).toBe(md.indexOf('<math'));
    expect(collectContentWarnings(md, {}).filter((w) => w.kind === 'unknownResourceId')).toEqual([]);
  });

  it('is read by default and off with markdown.mathml: false', () => {
    expect(codeParseOptions(resolveAllConfig({}))?.mathml).toBe(true);
    expect(codeParseOptions(resolveAllConfig({ markdown: { mathml: false } }))?.mathml).toBeUndefined();
    expect(resolveAllConfig({ markdown: { mathml: false } }).markdown).toEqual({ mathml: false });
    expect(resolveAllConfig({ markdown: { mathml: true } }).markdown).toBeUndefined();
    expect(stripConfigDefaults({ markdown: { mathml: false } } as never).markdown).toEqual({ mathml: false });
    expect(stripConfigDefaults({ markdown: { mathml: true } } as never).markdown).toBeUndefined();
  });

  it('warns about markup it cannot read', () => {
    const md = 'A <math><mi>x</mrow></math> and <math><apply><ci>y</ci></apply></math>.';
    const w = collectContentWarnings(md, {}).filter((x) => x.kind === 'math');
    expect(w.map((x) => x.kind === 'math' && x.problem)).toEqual(['mathmlInvalid', 'mathmlContentOnly']);
    expect(w[0]!.sourceStart).toBe(2);
    expect(collectContentWarnings(md, { markdown: { mathml: false } }).filter((x) => x.kind === 'math')).toEqual([]);
  });
});

describe('config rules 27', () => {
  it('pins an older configuration whose text holds <math>', () => {
    expect(CONFIG_VERSION).toBe(28);
    expect(pinLegacyMathML({})).toEqual({ markdown: { mathml: false } });
    expect(pinLegacyMathML({ markdown: { mathml: true } })).toEqual({ markdown: { mathml: true } });
    expect(migrateConfig({}, 26, { content: 'a <math><mi>x</mi></math>' })).toEqual({ markdown: { mathml: false } });
    expect(migrateConfig({}, 26, { content: 'plain text' })).toEqual({});
  });
});

describe('MathML reader: CodeQL findings (#2105)', () => {
  it('reads many attributes in linear time', () => {
    const many = Array.from({ length: 20_000 }, (_, i) => `a${i}="${'!'.repeat(3)}"`).join(' ');
    const t0 = performance.now();
    expect(tex(`<math ${many} display="block"><mi>x</mi></math>`)).toBe('x');
    expect(performance.now() - t0).toBeLessThan(1000);
  });

  it('escapes the text of mtext, a backslash as set minus', () => {
    expect(tex('<math><mstyle mathcolor="red"><mi>x</mi></mstyle></math>')).toContain('red');
    expect(tex('<math><mtext>a\\b {c} 5%</mtext></math>')).toBe('\\text{a∖b \\{c\\} 5\\%}');
  });
});
