import { describe, expect, it } from 'vitest';
import { buildDocument, createLayoutTapes } from '../../index.js';
import { createMeasurementCache } from '../../measure/index.js';
import { createLayoutWorker } from '../../worker/client.js';
import { documentCacheKey } from '../../worker/cacheKey.js';
import type { PostextConfig } from '../../types.js';
import { installSizedStub } from '../vertical/stub.js';

// #1788: the editing option is the content's own, read by every build of
// it: a build with tapes after an edit (a space typed, a paragraph cut, an
// empty paragraph opened) is the build without them, the worker carries
// the option and keeps the documents of the two layouts apart, and a text
// with nothing to keep is the document it is without the option.

installSizedStub();

const pt = (value: number) => ({ value, unit: 'pt' as const });
const config = { page: { width: pt(360), height: pt(480), margins: { top: pt(36), bottom: pt(36), left: pt(36), right: pt(36) } } } as PostextConfig;
const para = (n: number) => `Paragraph ${n} with enough words in it to run over several lines of a narrow column, and then a few more to be sure of it. `.repeat(3).trim();
const chapter = (paragraphs: number) => ['# A chapter', ...Array.from({ length: paragraphs }, (_, i) => para(i))].join('\n\n');

describe('a text that keeps nothing', () => {
  it('is laid out as without the option, and the document says the option was on', () => {
    const markdown = `${chapter(30)}\n\n- An item\n- Another\n\n> A quotation of some length, to be set over more than one line of the narrow column.\n\nThe end.\n`;
    const off = buildDocument({ markdown }, config, createMeasurementCache());
    const on = buildDocument({ markdown, editing: true }, config, createMeasurementCache());
    expect(off.editing).toBeUndefined();
    expect(on.editing).toBe(true);
    expect(JSON.stringify({ ...on, editing: undefined })).toBe(JSON.stringify(off));
  });
});

describe('a build with tapes in the editing layout', () => {
  it('gives the document a build without them gives, edit after edit', () => {
    const tapes = createLayoutTapes();
    let markdown = chapter(60);
    const both = () => {
      const plain = JSON.stringify(buildDocument({ markdown, editing: true }, config, createMeasurementCache()));
      const taped = JSON.stringify(buildDocument({ markdown, editing: true }, config, createMeasurementCache(), { tapes }));
      return { plain, taped, stats: tapes.stats };
    };
    /** The end of paragraph `n` in the text as it stands. */
    const endOf = (n: number) => markdown.indexOf(para(n)) + para(n).length;
    const insert = (at: number, text: string) => { markdown = markdown.slice(0, at) + text + markdown.slice(at); };
    expect(both().taped).toBe(both().plain);

    const edits: [string, () => void][] = [
      ['a space at the end of a paragraph', () => insert(endOf(50), ' ')],
      ['a second one', () => insert(endOf(50), ' ')],
      ['a word after them', () => insert(endOf(50) + 2, 'more')],
      ['a second space between two words', () => insert(markdown.indexOf(para(40)) + 'Paragraph'.length, ' ')],
      ['a paragraph cut in two', () => insert(markdown.indexOf(para(30)) + 'Paragraph 30 with'.length, '\n\n')],
      ['an empty paragraph after one', () => insert(endOf(20), '\n\n')],
      ['a letter typed into it', () => insert(endOf(20) + 2, 'x')],
      ['a forced break at the end of a paragraph', () => insert(endOf(10), '\\\n')],
      ['a forced break at the end of the text', () => { markdown += '\\\n'; }],
      ['an empty paragraph at the end of the text', () => { markdown += '\n\n\n'; }],
    ];
    edits.forEach(([name, edit], i) => {
      edit();
      const built = both();
      expect(built.taped === built.plain, name).toBe(true);
      // A space typed leaves the blocks as many as they were: the passes
      // start from a checkpoint before it, as for a letter. (A build after
      // the number of blocks changed starts from the first, as ever.)
      if (i < 4) {
        expect(built.stats.reasons.filter(Boolean), name).toEqual([]);
        expect(Math.min(...built.stats.startedAt), name).toBeGreaterThan(20);
      }
    });
  }, 120_000);

  it('follows the option when it is turned on and off under the same tapes', () => {
    const tapes = createLayoutTapes();
    const markdown = `${chapter(12)} \n\n\n\nOne  more.\n\n`;
    for (const editing of [false, true, false, true]) {
      const content = { markdown, ...(editing ? { editing: true } : {}) };
      const plain = buildDocument(content, config, createMeasurementCache());
      const taped = buildDocument(content, config, createMeasurementCache(), { tapes });
      expect(JSON.stringify(taped)).toBe(JSON.stringify(plain));
      expect(taped.editing).toBe(editing ? true : undefined);
    }
  });
});

describe('the layout worker and the editing option', () => {
  it('keeps the documents of the two layouts under two keys', () => {
    expect(documentCacheKey('k', { editing: true })).not.toBe(documentCacheKey('k', {}));
    expect(documentCacheKey('k', {})).toBe('k');
    expect(documentCacheKey('k', { editing: false })).toBe('k');
    expect(documentCacheKey(undefined, { editing: true })).toBeUndefined();
  });

  it('sends the option with the content of a build', async () => {
    class FakeWorker {
      listeners: ((event: unknown) => void)[] = [];
      sent: unknown[] = [];
      addEventListener(type: string, fn: (event: unknown) => void) { if (type === 'message') this.listeners.push(fn); }
      postMessage(msg: unknown) { this.sent.push(msg); }
      terminate() {}
    }
    const fake = new FakeWorker();
    const layout = createLayoutWorker({ worker: fake as unknown as Worker });
    const doc = buildDocument({ markdown: 'Text. ', editing: true }, config, createMeasurementCache());
    const built = layout.build({ markdown: 'Text. ', editing: true }, config, { tapesKey: 'chapter', cacheKey: 'k' });
    const message = fake.sent.at(-1) as { kind: string; id: number; content: { editing?: boolean }; tapesKey?: string };
    expect(message).toMatchObject({ kind: 'build', content: { markdown: 'Text. ', editing: true }, tapesKey: 'chapter' });
    for (const fn of fake.listeners) fn({ data: { kind: 'built', id: message.id, doc, stats: { passes: [], totalMs: 1 } } });
    expect((await built).editing).toBe(true);
    layout.dispose();
  });
});
