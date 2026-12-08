import { describe, expect, it } from 'vitest';
import { parseMarkdown } from '../../parse/index.js';
import type { ContentBlock } from '../../parse/index.js';
import { createLayoutAhead } from '../../ahead/index.js';
import { installSizedStub } from '../vertical/stub.js';
import { JUSTIFIED, build, expectCaretsInOrder, stopAt } from './kit.js';

// #1856: a heading written `text + ' {attrs}'`. In the editing layout its
// attribute block takes the one space before its `{` as the separator;
// the spaces typed at the title's end, before that one, are the title's,
// laid out and mapped as a heading's trailing spaces are without
// attributes (#1805). In print the title ends at its last letter, as ever.

installSizedStub();

const typed = (markdown: string): ContentBlock => parseMarkdown(markdown, { editing: true })[0]!;
const printed = (markdown: string): ContentBlock => parseMarkdown(markdown)[0]!;
const brief = (b: ContentBlock) => ({ text: b.text, sourceEnd: b.sourceEnd, sourceMap: b.sourceMap, attrs: b.attrs, attrSources: b.attrSources });

describe('spaces typed before a heading\'s attributes', () => {
  it('belong to the title with the editing option', () => {
    // `# Title` and one typed space, then the separator.
    expect(brief(typed('# Title  {lead="x"}\n\nBody'))).toEqual({
      text: 'Title ', sourceEnd: 8, sourceMap: [2, 3, 4, 5, 6, 7], attrs: { lead: 'x' }, attrSources: { lead: { start: 16, end: 17 } },
    });
    expect(typed('# Title  {lead="x"}\n\nBody').editing).toBe(true);
    expect(brief(typed('# Title   {lead="x"}'))).toEqual({
      text: 'Title  ', sourceEnd: 9, sourceMap: [2, 3, 4, 5, 6, 7, 8], attrs: { lead: 'x' }, attrSources: { lead: { start: 17, end: 18 } },
    });
    // The same text and map as the heading without attributes.
    const bare = typed('# Title \n\nBody');
    expect([bare.text, bare.sourceMap]).toEqual(['Title ', [2, 3, 4, 5, 6, 7]]);
  });

  it('leave the title as it was with one space, the separator', () => {
    const one = typed('# Title {lead="x"}\n\nBody');
    expect(brief(one)).toEqual({
      text: 'Title', sourceEnd: 7, sourceMap: [2, 3, 4, 5, 6], attrs: { lead: 'x' }, attrSources: { lead: { start: 15, end: 16 } },
    });
    expect(one.editing).toBeUndefined();
    // Written right after a Chinese title, with no separator.
    expect(brief(typed('# 第一回{lead="x"}'))).toMatchObject({ text: '第一回', sourceEnd: 5, attrs: { lead: 'x' } });
    expect(brief(typed('# 第一回 {lead="x"}'))).toMatchObject({ text: '第一回', sourceEnd: 5, attrs: { lead: 'x' } });
  });

  it('are the separator\'s in print', () => {
    for (const markdown of ['# Title {lead="x"}', '# Title  {lead="x"}', '# Title   {lead="x"}']) {
      const block = printed(markdown);
      expect(brief(block), markdown).toEqual({
        text: 'Title', sourceEnd: 7, sourceMap: [2, 3, 4, 5, 6], attrs: { lead: 'x' }, attrSources: { lead: { start: markdown.indexOf('x'), end: markdown.indexOf('x') + 1 } },
      });
    }
  });
});

describe('the caret at the end of a heading with attributes', () => {
  const { config } = JUSTIFIED;

  it('is drawn after the last space typed, on the heading\'s line', () => {
    const markdown = '# Title   {lead="x"}\n\nBody';
    const doc = build(markdown, config);
    const heading = doc.blocks.find((b) => b.type === 'heading')!;
    expect(heading.lines.map((l) => [l.text, l.hangingSpaces?.count])).toEqual([['Title', 2]]);
    const letter = stopAt(doc, 7);
    const first = stopAt(doc, 8);
    const second = stopAt(doc, 9);
    for (const stop of [first, second]) {
      expect(stop.caret.blockId).toBe(heading.id);
      expect(stop.line).toBe(letter.line);
    }
    expect(first.at).toBeGreaterThan(letter.at);
    expect(second.at).toBeGreaterThan(first.at);
    expectCaretsInOrder(doc, 0, markdown.length, 1);
  });

  it('stays after the last letter with no space typed', () => {
    const markdown = '# Title {lead="x"}\n\nBody';
    const doc = build(markdown, config);
    const heading = doc.blocks.find((b) => b.type === 'heading')!;
    const caret = stopAt(doc, 7);
    expect(caret.caret.blockId).toBe(heading.id);
    expect(caret.at).toBeCloseTo(stopAt(build('# Title\n\nBody', config), 7).at, 6);
  });
});

describe('a space typed before a heading\'s attributes, laid out ahead', () => {
  const { config } = JUSTIFIED;

  it('is laid out by the whole build, as the build gives it, key after key', () => {
    let markdown = '# Title {lead="x"}\n\nBody';
    let doc = build(markdown, config);
    const ahead = createLayoutAhead({ content: { editing: true }, config, budget: 1e6 });
    ahead.edit(doc, markdown, { start: 7, end: 7, text: '' });
    let at = 7;
    for (const key of [' ', ' ', 'B', 'e', 'e', 's']) {
      const result = ahead.edit(doc, markdown, { start: at, end: at, text: key });
      expect(result.refused, `key ${JSON.stringify(key)}`).toBeUndefined();
      expect(result.whole).toBe(true);
      markdown = markdown.slice(0, at) + key + markdown.slice(at);
      at++;
      expect(result.markdown).toBe(markdown);
      const built = build(markdown, config);
      expect(JSON.stringify(result.document!.pages)).toBe(JSON.stringify(built.pages));
      expect(JSON.stringify(result.document!.blocks)).toBe(JSON.stringify(built.blocks));
      doc = result.document!;
      expect(stopAt(doc, at).caret.blockId).toBe(doc.blocks[0]!.id);
    }
    expect(doc.blocks[0]!.lines.map((l) => l.text)).toEqual(['Title  Bees']);
    expect(markdown).toBe('# Title  Bees {lead="x"}\n\nBody');
    expect(typed(markdown).attrs).toEqual({ lead: 'x' });
  });

  it('is refused when no whole build is made', () => {
    const markdown = '# Title {lead="x"}\n\nBody';
    const doc = build(markdown, config);
    expect(createLayoutAhead({ content: { editing: true }, config, budget: 0 }).edit(doc, markdown, { start: 7, end: 7, text: ' ' }).refused).toBe('paragraph');
  });
});
