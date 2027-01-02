// Exercise standalone paragraphs through the same session ABI as a book.
// TestCells gives a CJK cell one em and ordinary letters half an em.
import { strict as assert } from 'node:assert';

export function paragraphCases(cases, data, fixture) {
  data.paragraphFace = fixture('packages/postext/src/__tests__/fixtures/measurement/TestCells.ttf');
  const measure = (value, width, options = {}, extra = {}) => [{
    op: 'measureParagraph', ...extra,
    font: { families: ['Test'], px: 16 }, widths: [width], lineHeight: 22,
    options: { textAlign: 'left', ...options },
    ...(typeof value === 'string' ? { text: value } : { spans: value }),
  }];
  const marked = (pageIndex, svg) => measure([
    { text: 'See ' }, { text: 'Fig. 1', ref: { resourceId: 'f1', pageIndex } },
    { text: '\ufffc', math: { tex: 'a' }, mathRender: { tex: 'a', widthPx: 19.25, displayMode: false, svg } },
    { text: '1', footnote: { id: 'fn' }, script: 'sup' },
  ], 340);
  const own = { optimal: true, optimalRagged: true, hyphenate: true };
  const compound = 'Different opportunities today';
  const keepBreaks = { path: 'rich', at: [5, 13, 20] };
  const koreanText = '그는 “안녕하세요”라고 말했다. 김철수·이영희 두 사람은 서울에서 부산까지…… 먼 길을 걸었다—정말로.';
  const koreanOptions = {
    optimal: true, optimalRagged: true, breakAfterDashes: true, cjkLineBreak: 'basic',
    cjkComposition: { language: 'ko', keepAll: true },
  };
  cases.paragraphs = [
    [{ op: 'font', family: 'Test' }, 'paragraphFace'],
    marked(0, '<svg id="a"/>'), marked(7, '<svg id="b"/>'),
    measure([
      { text: '寶玉' },
      { text: '甲戌側批', warichu: { id: 1, open: '〔', close: '〕', fontString: '400 8px Test' } },
      { text: '道，見維基一書。', links: [{ start: 3, end: 5, href: '#note' }] },
    ], 300),
    measure('甲乙\u200b丙丁Pneumonoultramicroscopic甲乙', 83),
    measure('甲¥5,999。乙', 30),
    measure('甲乙𠀀𪚥，😀，丁戊', 320, { writingMode: 'vertical-rl' }),
    measure([{ text: 'A' }, { text: '12', script: 'sup' }, { text: 'i', script: 'sub' }, { text: 'b' }], 72),
    measure(compound, 98, own, { language: 'en-US' }),
    measure(compound, 101, { ...own, keepBreaks }, { language: 'en-US' }),
    measure('甲乙120㎡，甲乙', 64),
    measure([{ text: '甲乙abcd\u200befgh乙' }], 64),
    measure('He said “yes”—then left… © 2026 · ok ± 5 § 2, 3×4 and 30×40.', 600, {
      writingMode: 'vertical-rl', optimal: true, optimalRagged: true, breakAfterDashes: true,
    }),
    measure([{ text: '参见' + 'x'.repeat(26) + '的说明和注释以及其他相关的内容' }], 120, { textAlign: 'justify' }),
    measure(koreanText, 416, koreanOptions, { language: 'ko' }),
    measure([{ text: '参见https://example.org/' + 'segment/'.repeat(7) + 'end的说明' }], 160),
    measure(koreanText, 416, { ...koreanOptions, keepBreaks: { path: 'rich', at: [27, 30] } }, { language: 'ko' }),
    measure('부산까지……오늘', 42, koreanOptions, { language: 'ko' }),
    measure('부산까지⋯⋯오늘', 42, koreanOptions, { language: 'ko' }),
  ];
  return ({ paragraphs }) => {
    const [, first, second, note, latin, price, symbols, stack, original, kept, unit, field,
      vertical, divided, korean, url, replayed, ellipses, midline] = paragraphs;
    for (const [result, page, id] of [[first, 0, 'a'], [second, 7, 'b']]) {
      const [, , ref, math, marker] = result.lines[0].segments;
      assert.deepEqual([ref.refResourceId, ref.refPageIndex], ['f1', page]);
      assert.equal(math.mathRender.svg, '<svg id="' + id + '"/>');
      assert.equal(math.width, 19.25);
      assert.equal(marker.footnoteId, 'fn');
    }
    const parts = note.lines[0].segments;
    assert.deepEqual(parts.map(s => s.text), ['寶玉', '〔', '甲戌側批', '〕', '道，見', '維基', '一書。']);
    assert.deepEqual([parts[2].warichu.upper, parts[2].warichu.lower], ['甲戌', '側批']);
    const lines = block => block.lines.map(l => l.text);
    assert.deepEqual(lines(latin), ['甲乙丙丁', 'Pneumo-', 'noultrami-', 'croscopic', '甲乙']);
    assert.equal(price.lines[1].numberOverflow, true);
    assert.equal(price.lines[1].text, '¥5,999');
    assert.equal(symbols.lines[0].cjkComposed, true);
    assert.equal(symbols.lines[0].bbox.width, 144);
    assert.equal(symbols.lines[0].text, '甲乙𠀀𪚥，😀，丁戊');
    assert.equal(stack.lines[0].segments[1].stacked, true);
    assert.equal(stack.lines[0].segments[1].width, 0);
    assert.deepEqual(original.breaks, keepBreaks);
    assert.deepEqual(lines(kept), lines(original));
    assert.deepEqual(lines(unit), ['甲乙', '120㎡，甲', '乙']);
    assert.deepEqual(lines(field), ['甲乙abcd', 'efgh乙']);
    const row = vertical.lines[0];
    assert.equal(row.bbox.width, 528);
    assert.equal(row.segments.reduce((total, s) => total + s.width, 0), row.bbox.width);
    const mixed = divided.lines.find(l => l.text === 'xxxxxxxxxxxx的');
    assert.equal(mixed.bbox.width, 120);
    assert.equal(mixed.segments.at(-2).tracking, 8);
    assert.ok(!mixed.ragged && !mixed.cjkLoose);
    assert.deepEqual(korean.breaks, { path: 'rich', at: [27, 30] });
    assert.ok(korean.lines[0].hyphenated && korean.lines[0].text.endsWith('걸었다—'));
    assert.deepEqual(replayed, korean);
    assert.deepEqual(lines(ellipses), ['부산까지', '……오늘']);
    assert.deepEqual(lines(midline), ['부산까지', '⋯⋯오늘']);
    assert.equal(lines(url).join(''), '参见https://example.org/' + 'segment/'.repeat(7) + 'end的说明');
    assert.ok(url.lines.length > 3 && url.lines.every(l => l.bbox.width <= 160));
  };
}
