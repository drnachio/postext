// A query for an editor can run between two reads of a composed page.
// Keep the independent label scope and fallback ink in every binding.
import { strict as assert } from 'node:assert';
import { postext } from './session-client.mjs';

const { decodeCompactValue } = await postext();

function* drawings(node) {
  if (!node || typeof node !== 'object') return;
  if (node.mathRender) yield node.mathRender;
  for (const child of Object.values(node)) yield* drawings(child);
}

export function formulaCases(cases, data, font, config, compose, page) {
  const request = (format, tex, options = {}) => [{ op: 'formula', format, tex, display: true, ...options }];
  const tagged = String.raw`x + \text{ecuación}\tag{5}`;
  const frac = String.raw`\frac{x}{y}`;
  const broken = String.raw`\sqrt{<x&`;
  const ink = '#8422aa';
  const edition = { ...config, math: { color: { model: 'hex', hex: ink } } };
  data.formulaPage = 'Take $\\text{ó}$.\n\n$$\nx+\\text{ecuación}\n$$';
  cases.formulas = [
    request('mathml', tagged),
    font, [{ op: 'open', config: edition }, 'formulaPage'], compose, page,
    request('drawing', tagged, { em: 16, containerWidthPx: 424 }),
    request('mathml', String.raw`\xyzzy`),
    request('mathml', broken),
    request('drawing', broken, { em: 16 }),
    request('drawing', frac, { em: 24, display: false, lineBoxPx: 8 }),
    request('omml', frac, { display: false }),
    request('omml', frac, { size: 31, font: 'A & "B"' }),
    request('mathml', tagged), page, [{ op: 'pageTree', page: 0 }],
  ];
  return ({ formulas }) => {
    const [label, , , , before, drawing, unknown, markup, error, inline, plain, styled, again, after, tree] = formulas;
    assert.deepEqual(label, again);
    assert.deepEqual(label.labels, ['(5)']);
    assert.ok(label.mathml.includes(tagged));
    assert.deepEqual(before, after);
    const all = [...drawings(decodeCompactValue(Uint8Array.from(Buffer.from(tree.base64, 'base64'))))];
    for (const display of [false, true]) {
      const shown = all.find(m => m.displayMode === display);
      assert.equal(shown.color, ink);
      assert.ok(shown.svg.startsWith(`<svg color="${ink}" `));
      const where = shown.svg.indexOf('ó</text>');
      assert.ok(where > 0);
      assert.equal(shown.svg.slice(0, where).split('<path ').length - 1, shown.fallbackText[0].beforePath);
      assert.equal(shown.paths.length > 0, display);
    }
    assert.equal(drawing.widthPx, 424);
    const at = drawing.svg.indexOf('ó</text>');
    assert.ok(at > 0);
    assert.equal(drawing.svg.slice(0, at).split('<path ').length - 1, drawing.fallbackText[0].beforePath);
    assert.deepEqual(unknown.unknownMacros, ['\\xyzzy']);
    assert.match(markup.mathml, /<merror>.*&lt;x&amp;/);
    assert.equal(error.error, markup.error);
    assert.equal(error.paths[0].fill, 'red');
    assert.ok(inline.heightPx > 0 && inline.heightPx <= 8.00001);
    assert.match(plain, /^<m:oMath><m:f>/);
    assert.doesNotMatch(plain, /w:rPr/);
    assert.match(styled, /^<m:oMathPara><m:oMath>/);
    assert.match(styled, /w:ascii="A &amp; &quot;B&quot;"/);
    assert.match(styled, /<w:sz w:val="31"\/><w:szCs w:val="31"\/>/);
  };
}
