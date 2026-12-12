import { describe, it, expect, beforeAll } from 'vitest';
import { buildDocument } from '../../pipeline/build.js';
import { createMeasurementCache } from '../../measure/index.js';
import { initMathEngine } from '../../math/index.js';
import { expandMathMacros } from '../../math/macros.js';
import { texToMathML } from '../../math/mathml.js';
import { initMathSpeech, mathSpeech, mathBraille, mathSpeechLocale } from '../../math/speech.js';
import { mathAccessOf, mathMarkup, mathAltText } from '../../math/access.js';
import { resolveMathConfig, stripMathDefaults } from '../../defaults/index.js';
import { renderToHtml } from '../../html-backend/render.js';
import type { PostextConfig, VDTDocument } from '../../index.js';

// Accessible maths (#1959): the book's macros, MathML beside the drawing,
// spoken alt text and the `math` warnings.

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

const pt = (value: number) => ({ value, unit: 'pt' as const });
const PAGE: PostextConfig = {
  page: { width: pt(400), height: pt(500), margins: { top: pt(20), bottom: pt(20), left: pt(20), right: pt(20) } },
  headings: { levels: [] },
};
const build = (markdown: string, config: PostextConfig = PAGE): VDTDocument =>
  buildDocument({ markdown }, config, createMeasurementCache());

describe('math.macros', () => {
  const macros = { R: '\\mathbb{R}', norm: '\\left\\lVert #1\\right\\rVert', pair: '(#1, #2)', twice: '\\R\\R' };

  it('expands a macro without arguments, kept apart from the word after it', () => {
    expect(expandMathMacros('x \\in \\R', macros)).toBe('x \\in {\\mathbb{R}}');
    expect(expandMathMacros('\\R x', macros)).toBe('{\\mathbb{R}} x');
  });

  it('fills the arguments, braced or one token', () => {
    expect(expandMathMacros('\\norm{v}', macros)).toBe('{\\left\\lVert v\\right\\rVert}');
    expect(expandMathMacros('\\pair a{b+c}', macros)).toBe('{(a, b+c)}');
    expect(expandMathMacros('\\norm\\alpha', macros)).toBe('{\\left\\lVert \\alpha\\right\\rVert}');
  });

  it('expands macros inside macros, leaves other commands and stops a loop', () => {
    expect(expandMathMacros('\\twice', macros)).toBe('{{\\mathbb{R}}{\\mathbb{R}}}');
    expect(expandMathMacros('\\Real + \\frac{1}{2}', macros)).toBe('\\Real + \\frac{1}{2}');
    expect(() => expandMathMacros('\\loop', { loop: '\\loop x' })).not.toThrow();
  });

  it('accepts a name written with its backslash, and keeps the TeX without macros', () => {
    expect(expandMathMacros('\\R', { '\\R': '\\mathbb{R}' })).toBe('{\\mathbb{R}}');
    expect(expandMathMacros('a+b', undefined)).toBe('a+b');
  });

  it('draws the expansion: the formula is as wide as the one written out', () => {
    const config = { ...PAGE, math: { macros: { R: '\\mathbb{R}' } } };
    const macro = build('$$x \\in \\R$$', config);
    const plain = build('$$x \\in {\\mathbb{R}}$$', PAGE);
    const width = (d: VDTDocument) => d.pages[0]!.columns[0]!.blocks.find((b) => b.mathRender)!.mathRender!.widthPx;
    expect(width(macro)).toBeCloseTo(width(plain), 3);
  });

  it('round-trips through the defaults', () => {
    const r = resolveMathConfig({ macros: { R: '\\mathbb{R}' }, altText: 'speech', output: { epub: 'mathml' }, speech: { style: 'mathspeak' } });
    expect(r.output).toEqual({ html: 'mathml+svg', epub: 'mathml' });
    expect(stripMathDefaults(r)).toEqual({ macros: { R: '\\mathbb{R}' }, altText: 'speech', output: { epub: 'mathml' }, speech: { style: 'mathspeak' } });
    expect(stripMathDefaults(resolveMathConfig(undefined))).toBeUndefined();
  });
});

describe('MathML', () => {
  it('writes MathML Core with the TeX as an annotation', () => {
    const r = texToMathML('\\frac{a}{b} + x^2', false)!;
    expect(r.mathml).toMatch(/^<math xmlns="http:\/\/www\.w3\.org\/1998\/Math\/MathML"/);
    expect(r.mathml).toContain('<mfrac><mi>a</mi><mi>b</mi></mfrac>');
    expect(r.mathml).toContain('<msup><mi>x</mi><mn>2</mn></msup>');
    expect(r.mathml).toContain('<annotation encoding="application/x-tex">\\frac{a}{b} + x^2</annotation>');
    expect(r.unsupported).toEqual([]);
  });

  it('marks a display formula and reports an unknown command', () => {
    expect(texToMathML('a', true)!.mathml).toContain('display="block"');
    expect(texToMathML('\\foo + 1', false)!.unknownMacros).toEqual(['\\foo']);
  });
});

describe('speech and braille', () => {
  it('knows the languages it speaks', () => {
    expect(mathSpeechLocale('es-MX')).toBe('es');
    expect(mathSpeechLocale('no')).toBe('nb');
    expect(mathSpeechLocale('zh')).toBeNull();
  });

  it('reads a formula aloud in English and Spanish', async () => {
    expect(await initMathSpeech('en')).toBe(true);
    expect(mathSpeech('\\frac{a}{b}', false, 'en')).toMatch(/a over b/);
    expect(await initMathSpeech('es', 'mathspeak')).toBe(true);
    expect(mathSpeech('x^2', false, 'es', 'mathspeak')).toMatch(/x/);
    expect(mathSpeech('x^2', false, 'en')).toBeNull();
    expect(await initMathSpeech('zh')).toBe(false);
    // An upright operator name is read as its letter, not as "normal E".
    await initMathSpeech('en');
    expect(mathSpeech('\\operatorname{E}[X]', false, 'en')).toBe('E of X');
  }, 60_000);

  it('writes braille cells', async () => {
    const cells = await mathBraille('x^2', false, 'nemeth');
    expect(cells).toMatch(/^[⠀-⣿]+$/);
  }, 60_000);
});

describe('HTML output', () => {
  const svg = '<svg xmlns="http://www.w3.org/2000/svg"><path d=""/></svg>';
  const access = mathAccessOf(resolveMathConfig(undefined), 'html', 'en');

  it('puts the MathML beside the drawing, which assistive technology skips', () => {
    const m = mathMarkup('x^2', false, svg, access);
    expect(m.mathml).toBe(true);
    expect(m.html).toContain('<svg aria-hidden="true" focusable="false"');
    expect(m.html).toContain('<math ');
  });

  it('writes the drawing alone, named by its TeX, or the MathML alone', () => {
    expect(mathMarkup('x^2', false, svg, { ...access, mode: 'svg' }).html).toContain('role="math" aria-label="x^2"');
    expect(mathMarkup('x^2', false, svg, { ...access, mode: 'mathml' }).html).not.toContain('<svg');
    expect(mathAltText('x^2', false, { ...access, altText: 'none' })).toBe('');
  });

  it('renders a book with MathML in its HTML', () => {
    const html = renderToHtml(build('Let $x^2$ be.\n\n$$\\frac{a}{b}$$'));
    expect(html.match(/<math /g)?.length).toBe(2);
    const plain = renderToHtml(build('Let $x^2$ be.', { ...PAGE, math: { output: { html: 'svg' } } }));
    expect(plain).not.toContain('<math ');
    expect(plain).toContain('aria-label="x^2"');
  });
});

describe('math warnings', () => {
  const kinds = (d: VDTDocument) => (d.contentWarnings ?? []).filter((w) => w.kind === 'math');

  it('reports an unknown command once and a MathML element outside Core', () => {
    const doc = build('$\\foo + 1$ and again $\\foo + 1$.\n\n$$\\enclose{circle}{x}$$');
    const ws = kinds(doc);
    expect(ws.filter((w) => w.kind === 'math' && w.problem === 'macroUnknown')).toHaveLength(1);
    expect(ws.some((w) => w.kind === 'math' && w.problem === 'mathmlUnsupported' && w.name === 'menclose')).toBe(true);
  });

  it('is quiet once the macro is defined, and reports speech in a language it does not speak', () => {
    expect(kinds(build('$\\foo + 1$', { ...PAGE, math: { macros: { foo: 'y' } } }))).toEqual([]);
    const zh = kinds(build('$x$', { ...PAGE, locale: 'zh', math: { altText: 'speech' } }));
    expect(zh.map((w) => w.kind === 'math' && w.problem)).toEqual(['speechUnavailable']);
  });
});
