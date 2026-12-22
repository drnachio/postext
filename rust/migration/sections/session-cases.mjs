// The standard binding transcript runs in WASM, a browser and worker,
// the Node addon and Python. No extra font files or network requests.
import { strict as assert } from 'node:assert';

export function designCases(cases, data) {
  const element = (id, content) => ({
    kind: 'text', id, content, fontFamily: 'EB Garamond', inlineMarks: true,
    placement: { anchor: { to: 'page', edge: 'top-left' } }, overflow: 'wrap',
  });
  const title = 'OCEAN', words = 'Water moves **around** the world';
  const config = {
    headingStyles: [{ id: 'blue', hidden: true, header: {
      elements: [element('title', title), element('words', words)],
    } }],
    footer: { elements: [] },
  };
  const page = { op: 'pageDesign', page: 0, glyphs: true, revision: 0 };
  const review = { op: 'contentInConfig', revision: 0 };
  data.designTitle = '# Ocean {style=blue}';
  data.designEdit = 'Rain';
  cases['section-design'] = [
    [{ op: 'contentInConfig', config }], [{ op: 'font', family: 'EB Garamond' }, 'face'],
    [{ op: 'open', config }, 'designTitle'], [{ op: 'compose' }], [page], [review],
    [{ op: 'page', page: 0, glyphs: true, designs: true }],
    [{ op: 'edit', chapter: 0, start: 2, end: 7, unit: 'utf8', revision: 0 }, 'designEdit'],
    [page], [review], [{ ...page, revision: 1 }], [{ ...review, revision: 1 }],
  ];
  data.designPart = ':::toc{levels="1"}\n\n:::part{title="An island" number="IV"}\n:::\n\n# Coast\n\nSand.';
  const book = { header: { elements: [] }, footer: { elements: [] },
    layout: { layoutType: 'single' }, parts: { breakBefore: { parity: 'any' } } };
  cases['part-design'] = [
    [{ op: 'font', family: 'EB Garamond' }, 'face'], [{ op: 'open', config: book }, 'designPart'],
    [{ op: 'compose' }], [page], [{ ...page, page: 1 }],
  ];
  return output => {
    const section = output['section-design'];
    assert.equal(section[0][0].ownerId, 'blue');
    assert.deepEqual(section[0], section[5]);
    assert.deepEqual(section[4], section[6].design);
    assert.deepEqual(section[4].running.map(e => e.content.kind), ['heading', 'paragraph']);
    const { text, spans } = section[4].running[1].content;
    const mark = spans.find(s => s.bold);
    assert.equal(text.slice(mark.start, mark.end), 'around');
    assert.equal(section[8].failure, 'stale-revision');
    assert.equal(section[9].failure, 'stale-revision');
    assert.equal(section[10].hidden[0].title, 'Rain');
    assert.ok(section[10].running.every(e => e.content === null));
    assert.deepEqual(section[11], section[5]);
    const part = output['part-design'];
    assert.ok(part[3].contents.length);
    assert.equal(part[4].part.number, 'IV');
    assert.ok(part[4].partBand.text.includes('An island'));
  };
}
