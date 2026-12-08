import { describe, expect, it } from 'vitest';
import { createLayoutAhead } from '../../ahead/index.js';
import type { OutlineEntry, PostextContent } from '../../types.js';
import type { VDTDocument } from '../../vdt.js';
import { installSizedStub } from '../vertical/stub.js';
import { JUSTIFIED, SETTINGS, build } from '../editing/kit.js';
import { buildDocument } from '../../index.js';

// #1871: a key laid out ahead moves the places a document names in its
// chapter's body (front matter left out) as a build of the text after it
// names them: the heading each contents entry lists, the index marks and
// the anchors. Those of a book outline the host gives stay as given.

installSizedStub();

/** The places in the body a document names, in order. */
function bodyPlaces(doc: VDTDocument) {
  return {
    contents: doc.blocks.filter((b) => b.tocEntry).map((b) => b.tocEntry!.headingSource),
    index: (doc.indexMarks ?? []).map((m) => m.sourceStart),
    anchors: (doc.anchors ?? []).filter((a) => a.sourceStart !== undefined).map((a) => a.sourceStart),
  };
}

const chapter = (long: string) => [
  '---',
  'title: A Book of Places',
  'author: Someone',
  '---',
  '',
  ':::toc',
  ':::',
  '',
  `${long} :index[first term] and :anchor{#here} more.`,
  '',
  '# The first heading',
  '',
  `${long} :index[second term]`,
  '',
  '# The second heading',
  '',
  `${long} :anchor{#there} :index[third term]`,
].join('\n');

/** The keys of a person at `at`: two letters, one taken back, Enter and
 *  the join. */
const keys = (at: number) => [
  { start: at, end: at, text: 'x' },
  { start: at + 1, end: at + 1, text: 'y' },
  { start: at + 1, end: at + 2, text: '' },
  { start: at + 1, end: at + 1, text: '\n\n' },
  { start: at + 1, end: at + 3, text: '' },
];

describe('the places in the body after a key laid out ahead', () => {
  for (const setting of SETTINGS) {
    for (const editing of [false, true]) {
      it(`are the build's (${setting.name}${editing ? ', editing layout' : ''})`, () => {
        let markdown = chapter(setting.long);
        let doc = build(markdown, setting.config, editing);
        expect(bodyPlaces(doc).contents.length).toBeGreaterThan(1);
        expect(bodyPlaces(doc).index).toHaveLength(3);
        const ahead = createLayoutAhead({ content: editing ? { editing: true } : {}, config: setting.config, budget: 1e6 });
        let laid = 0;
        // In the paragraph before the headings, and in the one between them.
        for (const at of [markdown.indexOf(setting.long) + 10, markdown.indexOf('# The first heading') + 40]) {
          for (const edit of keys(at)) {
            const result = ahead.edit(doc, markdown, edit);
            if (!result.document) continue;
            laid++;
            const built = build(result.markdown!, setting.config, editing);
            expect(bodyPlaces(result.document), JSON.stringify(edit)).toEqual(bodyPlaces(built));
            markdown = result.markdown!;
            doc = built;
          }
        }
        expect(laid).toBeGreaterThan(4);
      });
    }
  }

  it('with the front matter changed, are those of the body', () => {
    const markdown = chapter(JUSTIFIED.long);
    const doc = build(markdown, JUSTIFIED.config);
    const ahead = createLayoutAhead({ content: { editing: true }, config: JUSTIFIED.config });
    const at = markdown.indexOf('# The first heading') + 40;
    const result = ahead.edit(doc, markdown, { start: at, end: at, text: 'x' });
    expect(result.document).toBeDefined();
    const before = bodyPlaces(doc);
    const after = bodyPlaces(result.document!);
    // The first contents entry, the first mark and the first anchor stand
    // before the key; the others after it.
    const body = markdown.indexOf(':::toc');
    expect(after.contents).toEqual(before.contents.map((s) => (s! + body >= at ? s! + 1 : s)));
    expect(after.index).toEqual(before.index.map((s) => (s + body >= at ? s + 1 : s)));
    expect(after.anchors).toEqual(before.anchors.map((s) => (s! + body >= at ? s! + 1 : s)));
    expect(after.index[0]).toBe(before.index[0]);
    expect(after.index[2]).toBe(before.index[2]! + 1);
  });

  it('given by the host in a book outline, stay as given', () => {
    const markdown = chapter(JUSTIFIED.long);
    const outline: OutlineEntry[] = [
      { kind: 'heading', level: 1, title: 'Elsewhere', number: '', numbered: false, listed: true, pageLabel: '7', headingSource: 5000 },
      { kind: 'heading', level: 1, title: 'Further on', number: '', numbered: false, listed: true, pageLabel: '9', headingSource: 9000 },
    ];
    const content: Omit<PostextContent, 'markdown'> = { editing: true, outline };
    const doc = buildDocument({ ...content, markdown }, JUSTIFIED.config);
    expect(bodyPlaces(doc).contents).toEqual([5000, 9000]);
    const ahead = createLayoutAhead({ content, config: JUSTIFIED.config });
    const at = markdown.indexOf(JUSTIFIED.long) + 10;
    const result = ahead.edit(doc, markdown, { start: at, end: at, text: 'x' });
    expect(result.document).toBeDefined();
    const built = buildDocument({ ...content, markdown: result.markdown! }, JUSTIFIED.config);
    expect(bodyPlaces(result.document!).contents).toEqual([5000, 9000]);
    expect(bodyPlaces(built).contents).toEqual([5000, 9000]);
  });
});
