import { describe, it, expect, beforeAll } from 'vitest';
import { strFromU8, strToU8, unzipSync, zipSync } from '../../util/compress.js';
import { buildDocument } from '../../pipeline/build.js';
import { createMeasurementCache } from '../../measure/index.js';
import { initMathEngine } from '../../math/index.js';
import { renderToHtml } from '../../html-backend/render.js';
import { contentHasMath } from '../../parse/index.js';
import { semanticDocx } from '../../word/semantic/index.js';
import { applyDocxEdits } from '../../word/roundtrip/index.js';
import { jatsDocument } from '../../jats/document.js';
import { renderToBrf } from '../../braille/document.js';
import type { PostextConfig, VDTDocument } from '../../index.js';

// MathML written in the text (#2105) reaches every output a TeX formula
// reaches: the drawing and its MathML in HTML, OMML in Word, MathML in
// JATS, Nemeth in braille; and a chapter whose only formulas are MathML
// still starts the maths engine (worker, React).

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
const MD = 'Let <math><msup><mi>x</mi><mn>2</mn></msup></math> be.\n\n<math display="block" id="eq:f"><mfrac><mi>a</mi><mi>b</mi></mfrac></math>\n\nSee \\eqref{eq:f}.\n';
const build = (markdown: string, config: PostextConfig = PAGE): VDTDocument =>
  buildDocument({ markdown }, config, createMeasurementCache());

describe('MathML written in the text, in every output', () => {
  it('starts the maths engine for a chapter whose formulas are all MathML', () => {
    expect(contentHasMath({ markdown: 'Only <math><mi>x</mi></math> here.' })).toBe(true);
    expect(contentHasMath({ markdown: 'No formula.' })).toBe(false);
  });

  it('is drawn in the layout and written as MathML in HTML', () => {
    const doc = build(MD);
    const html = renderToHtml(doc);
    expect(html.match(/<math /g)?.length).toBe(2);
    expect(html).not.toContain('&lt;math');
    expect(html).toContain('<msup>');
  });

  it('is an OMML formula in Word', async () => {
    const bytes = await semanticDocx({ chapters: [{ id: 'c1', markdown: MD }], config: PAGE });
    const xml = strFromU8(unzipSync(bytes)['word/document.xml']!);
    expect(xml.match(/<m:oMath>/g)?.length).toBeGreaterThanOrEqual(2);
    expect(xml).not.toContain('&lt;math');
    expect(xml).not.toContain('&lt;mi&gt;');
    // The display formula is an equation, numbered as the book numbers it.
    expect(xml).not.toContain('ptx:raw:math');
    expect(xml).toMatch(/<w:tab\/><\/w:r><w:r><w:t xml:space="preserve">\(1\)<\/w:t>/);
    expect(xml).toContain('w:anchor="eq_f"');
    expect(xml).toContain('w:name="eq_f"');
  });

  it('reads back from Word as the MathML it was written as', async () => {
    const chapters = [{ id: 'c1', markdown: MD }];
    const bytes = await semanticDocx({ chapters, config: PAGE });
    expect(applyDocxEdits(bytes, { chapters }).edits).toEqual([]);
    const files = unzipSync(bytes);
    files['word/document.xml'] = strToU8(strFromU8(files['word/document.xml']!).replace('> be.<', '> is.<'));
    const r = applyDocxEdits(zipSync(files), { chapters });
    expect(r.chapters[0]!.markdown).toBe(MD.replace(' be.', ' is.'));
  });

  it('numbers a TeX \\label in Word too, where it fell back to raw source', async () => {
    const md = '$$\\frac{a}{b} \\label{eq:f}$$\n\nSee \\eqref{eq:f}.\n';
    const xml = strFromU8(unzipSync(await semanticDocx({ chapters: [{ id: 'c1', markdown: md }], config: PAGE }))['word/document.xml']!);
    expect(xml).not.toContain('ptx:raw:math');
    expect(xml).toContain('<m:f>');
    expect(xml).toMatch(/<w:tab\/><\/w:r><w:r><w:t xml:space="preserve">\(1\)<\/w:t>/);
    expect(xml).toContain('w:anchor="eq_f"');
    expect(xml).toContain('w:name="eq_f"');
  });

  it('is MathML in JATS, the display one a numbered formula', async () => {
    const r = await jatsDocument({ chapters: [{ id: 'a.md', markdown: MD }], config: PAGE });
    expect(r.xml).toContain('<inline-formula');
    expect(r.xml).toContain('<disp-formula id=');
    expect(r.xml).toContain('<mml:math');
    expect(r.xml).not.toContain('&lt;math');
  });

  it('is Nemeth in braille, not the markup spelled out', async () => {
    const r = await renderToBrf({ chapters: [{ id: 'c1', markdown: MD }] });
    const fromTex = await renderToBrf({ chapters: [{ id: 'c1', markdown: 'Let $x^2$ be.\n\n$$\\frac{a}{b} \\label{eq:f}$$\n\nSee \\eqref{eq:f}.\n' }] });
    expect(r.brf).toBe(fromTex.brf);
  });

  it('prints the markup in every output when markdown.mathml is false', async () => {
    const off: PostextConfig = { ...PAGE, markdown: { mathml: false } };
    expect(renderToHtml(build(MD, off))).toContain('&lt;math&gt;');
    const r = await jatsDocument({ chapters: [{ id: 'a.md', markdown: MD }], config: off });
    expect(r.xml).toContain('&lt;math&gt;');
  });
});
