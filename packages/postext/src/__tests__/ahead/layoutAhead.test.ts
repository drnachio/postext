import { describe, expect, it } from 'vitest';
import { createLayoutAhead } from '../../ahead/index.js';
import type { LayoutAheadResult } from '../../ahead/index.js';
import type { PostextConfig } from '../../types.js';
import type { VDTDocument } from '../../vdt.js';
import { installSizedStub } from '../vertical/stub.js';
import { JUSTIFIED, RIGHT_TO_LEFT, SETTINGS, VERTICAL, build } from '../editing/kit.js';

// #1792: an edit inside one paragraph that keeps its lines, laid out ahead
// of the build. Whatever it gives is what the build gives.

installSizedStub();

/** `a` and `b` are the same layout: numbers within a millionth. */
function expectSame(a: unknown, b: unknown, at = 'document'): void {
  if (typeof a === 'number' && typeof b === 'number') {
    expect(Math.abs(a - b), `${at}: ${a} / ${b}`).toBeLessThanOrEqual(1e-6);
    return;
  }
  if (typeof a !== 'object' || a === null || typeof b !== 'object' || b === null) {
    expect(a, at).toEqual(b);
    return;
  }
  const keys = new Set([...Object.keys(a), ...Object.keys(b)]);
  for (const key of keys) expectSame((a as Record<string, unknown>)[key], (b as Record<string, unknown>)[key], `${at}.${key}`);
}

const typed = (markdown: string, at: number, text: string, removed = 0) => ({ edit: { start: at, end: at + removed, text }, after: markdown.slice(0, at) + text + markdown.slice(at + removed) });

function given(result: LayoutAheadResult): VDTDocument {
  expect(result.refused).toBeUndefined();
  return result.document!;
}

describe('a letter typed in a paragraph', () => {
  for (const setting of SETTINGS) {
    for (const editing of [false, true]) {
      it(`gives the document the build gives (${setting.name}${editing ? ', editing layout' : ''})`, () => {
        const markdown = `${setting.a}\n\n${setting.long}\n\n${setting.b}`;
        const doc = build(markdown, setting.config, editing);
        const ahead = createLayoutAhead({ content: editing ? { editing: true } : {}, config: setting.config });
        const at = setting.a.length + 2 + 9;
        const { edit, after } = typed(markdown, at, setting === VERTICAL ? '也' : 'i');
        const result = ahead.edit(doc, markdown, edit);
        const next = given(result);
        const built = build(after, setting.config, editing);
        expectSame(next.pages, built.pages, 'pages');
        expectSame(next.blocks, built.blocks, 'blocks');
        expect(result.markdown).toBe(after);
      });
    }
  }

  it('gives the document back for an edit that changes nothing, and the key after it as the build has it (#1824)', () => {
    const markdown = `# Título\n\n${JUSTIFIED.a}\n\n${JUSTIFIED.long}\n\n${JUSTIFIED.b}`;
    const doc = build(markdown, JUSTIFIED.config, true);
    const ahead = createLayoutAhead({ content: { editing: true }, config: JUSTIFIED.config });
    const at = markdown.indexOf(JUSTIFIED.long) + 9;
    // Where the caret was put: the paragraph is laid out alone, nothing changes.
    const ready = ahead.edit(doc, markdown, { start: at, end: at, text: '' });
    expect(ready.document).toBe(doc);
    expect(ready.markdown).toBe(markdown);
    expect(ready.paint).toEqual([]);
    const { edit, after } = typed(markdown, at, 'i');
    const next = given(ahead.edit(doc, markdown, edit));
    expectSame(next.pages, build(after, JUSTIFIED.config, true).pages, 'pages');
    // Where a key would wait for the build, nothing is readied.
    expect(ahead.edit(doc, markdown, { start: 3, end: 3, text: '' }).refused).toBe('paragraph');
  });

  it('gives it key after key, each from the document before', () => {
    let markdown = `${JUSTIFIED.a}\n\n${JUSTIFIED.long}\n\n${JUSTIFIED.b}`;
    let doc = build(markdown, JUSTIFIED.config, true);
    const ahead = createLayoutAhead({ content: { editing: true }, config: JUSTIFIED.config, budget: 0 });
    let at = JUSTIFIED.a.length + 2 + 20;
    let forecast = 0;
    for (const key of ['a', 'b', ' ', 'c', '', '']) {
      const { edit, after } = key === '' ? typed(markdown, at - 1, '', 1) : typed(markdown, at, key);
      at += key === '' ? -1 : 1;
      const result = ahead.edit(doc, markdown, edit);
      const built = build(after, JUSTIFIED.config, true);
      if (result.document) {
        expectSame(result.document.pages, built.pages, `pages after ${JSON.stringify(key)}`);
        expectSame(result.document.blocks, built.blocks, `blocks after ${JSON.stringify(key)}`);
        forecast++;
      } else {
        // A key that changes how many lines the paragraph takes is not laid
        // out in its paragraph; with no whole build (`budget` 0) it waits
        // for the build, and the keys after it go on from that build.
        expect(result.refused).toBe('lines');
        expect(built.blocks[1]!.lines.length).not.toBe(doc.blocks[1]!.lines.length);
      }
      doc = result.document ?? built;
      markdown = after;
    }
    expect(forecast).toBeGreaterThanOrEqual(4);
  });

  it('refuses a document laid out the other way: with the editing layout or without it', () => {
    const markdown = `${JUSTIFIED.a}\n\n${JUSTIFIED.long}`;
    const at = JUSTIFIED.a.length + 2 + 9;
    const plain = build(markdown, JUSTIFIED.config, false);
    expect(createLayoutAhead({ content: { editing: true }, config: JUSTIFIED.config }).edit(plain, markdown, typed(markdown, at, 'i').edit).refused).toBe('alone');
    const editing = build(markdown, JUSTIFIED.config, true);
    expect(createLayoutAhead({ config: JUSTIFIED.config }).edit(editing, markdown, typed(markdown, at, 'i').edit).refused).toBe('alone');
  });

  it('moves the places of a part that opens after the paragraph, its title\'s end too', () => {
    const paras = Array.from({ length: 30 }, (_, i) => `${JUSTIFIED.long} ${i}`);
    const markdown = [...paras.slice(0, 5), ':::part{title="Second part"}\n:::', ...paras.slice(5)].join('\n\n');
    const doc = build(markdown, JUSTIFIED.config);
    const ahead = createLayoutAhead({ content: { editing: true }, config: JUSTIFIED.config });
    // The first place in the first paragraph where a letter moves no line.
    let result = ahead.edit(doc, markdown, typed(markdown, 40, 'i').edit);
    for (let at = 47; at < 400 && !result.document; at += 7) result = ahead.edit(doc, markdown, typed(markdown, at, 'i').edit);
    const next = given(result);
    const built = build(result.markdown!, JUSTIFIED.config);
    const part = built.pages.find((p) => p.partInfo?.titleSourceEnd !== undefined)!.partInfo!;
    expect(part.titleSourceEnd).toBe(doc.pages.find((p) => p.partInfo?.titleSourceEnd !== undefined)!.partInfo!.titleSourceEnd! + 1);
    expectSame(next.pages, built.pages, 'pages');
  });

  it('leaves the document it was given as it was, and shares what did not change', () => {
    const before = Array.from({ length: 30 }, (_, i) => `${JUSTIFIED.long} ${i}`).join('\n\n');
    const markdown = `${before}\n\n${JUSTIFIED.long}\n\n${JUSTIFIED.b}`;
    const doc = build(markdown, JUSTIFIED.config, true);
    expect(doc.pages.length).toBeGreaterThan(2);
    const frozen = JSON.stringify(doc);
    const ahead = createLayoutAhead({ content: { editing: true }, config: JUSTIFIED.config });
    const at = before.length + 2 + 9;
    const result = ahead.edit(doc, markdown, typed(markdown, at, 'i').edit);
    const next = given(result);
    expect(JSON.stringify(doc)).toBe(frozen);
    expect(next).not.toBe(doc);
    // The paragraph is on the last page: the pages before it name no place
    // after the edit, and are the document's own.
    const edited = next.blocks.find((b) => b.sourceStart === before.length + 2)!;
    expect(edited.pageIndex).toBeGreaterThan(0);
    for (let i = 0; i < edited.pageIndex; i++) expect(next.pages[i]).toBe(doc.pages[i]);
    expect(next.pages[edited.pageIndex]).not.toBe(doc.pages[edited.pageIndex]);
    expect(next.pages[edited.pageIndex]!.columns.some((c) => c.blocks.includes(edited))).toBe(true);
    // One area to paint, on that page, around the paragraph.
    expect(result.paint).toHaveLength(1);
    const { pageIndex, box } = result.paint![0]!;
    expect(pageIndex).toBe(edited.pageIndex);
    expect(box.x).toBeLessThanOrEqual(edited.bbox.x);
    expect(box.y).toBeLessThanOrEqual(edited.bbox.y);
    expect(box.x + box.width).toBeGreaterThanOrEqual(edited.bbox.x + edited.bbox.width);
    expect(box.y + box.height).toBeGreaterThanOrEqual(edited.bbox.y + edited.bbox.height);
  });

  it('moves the places of what comes after it', () => {
    const markdown = `${JUSTIFIED.long}\n\n${JUSTIFIED.b} two`;
    const doc = build(markdown, JUSTIFIED.config, true);
    const ahead = createLayoutAhead({ content: { editing: true }, config: JUSTIFIED.config });
    const next = given(ahead.edit(doc, markdown, typed(markdown, 9, 'i').edit));
    const last = (d: VDTDocument) => d.blocks[d.blocks.length - 1]!;
    expect(last(next).sourceStart).toBe(last(doc).sourceStart! + 1);
    expect(last(next).sourceMap![0]).toBe(last(doc).sourceMap![0]! + 1);
    expect(last(next).lines[0]!.sourceStart).toBe(last(doc).lines[0]!.sourceStart! + 1);
    // The words of a line are not copied.
    expect(last(next).lines[0]!.segments).toBe(last(doc).lines[0]!.segments);
  });
});

describe('a paragraph cut by a column', () => {
  const twoColumns = { ...JUSTIFIED.config, layout: { columns: 2 } } as PostextConfig;

  it('takes its new lines in both columns', () => {
    const markdown = Array.from({ length: 9 }, () => JUSTIFIED.long).join(' ') + `\n\n${JUSTIFIED.b}`;
    const doc = build(markdown, twoColumns, true);
    const parts = doc.blocks.filter((b) => b.contentIndex === doc.blocks[0]!.contentIndex);
    expect(parts.length).toBeGreaterThan(1);
    const ahead = createLayoutAhead({ content: { editing: true }, config: twoColumns });
    for (const at of [9, parts[1]!.sourceStart! + 9]) {
      const { edit, after } = typed(markdown, at, 'i');
      const result = ahead.edit(doc, markdown, edit);
      const next = given(result);
      const built = build(after, twoColumns, true);
      expectSame(next.pages, built.pages, 'pages');
      expectSame(next.blocks, built.blocks, 'blocks');
    }
  });
});

describe('what is not laid out ahead', () => {
  const markdown = `---\ntitle: Bees\n---\n\n# Hives\n\n${JUSTIFIED.long}\n\n- ${JUSTIFIED.a}\n\n${JUSTIFIED.b}`;
  const doc = build(markdown, JUSTIFIED.config, true);
  const ahead = () => createLayoutAhead({ content: { editing: true }, config: JUSTIFIED.config, budget: 0 });
  const paragraph = markdown.indexOf(JUSTIFIED.long);

  it('an edit with a carriage return, or in the front matter', () => {
    // A line feed is Enter or a join (#1843, `layoutAheadBreaks.test.ts`).
    expect(ahead().edit(doc, markdown, { start: paragraph + 9, end: paragraph + 9, text: '\r\n' }).refused).toBe('edit');
    expect(ahead().edit(doc, markdown, { start: 8, end: 8, text: 'x' }).refused).toBe('edit');
  });

  it('an edit in a heading', () => {
    const at = markdown.indexOf('Hives') + 2;
    expect(ahead().edit(doc, markdown, { start: at, end: at, text: 'x' }).refused).toBe('paragraph');
  });

  it('an edit that gives the paragraph a line more', () => {
    const result = ahead().edit(doc, markdown, { start: paragraph + 9, end: paragraph + 9, text: ' and a good many more words than fit on the line it had' });
    expect(result.document).toBeNull();
    expect(result.refused).toBe('lines');
  });

  it('a marker typed where the paragraph begins', () => {
    const result = ahead().edit(doc, markdown, { start: paragraph, end: paragraph, text: '# ' });
    expect(result.document).toBeNull();
    expect(result.refused).toBe('structure');
  });

  it('a paragraph in a frame of a composed page, while one in the flow beside that page is (#1824)', () => {
    const mm = (value: number) => ({ value, unit: 'mm' as const });
    const config: PostextConfig = {
      ...JUSTIFIED.config,
      pageTemplates: [{ id: 'sheet', header: false, footer: false, frames: [{ name: 'text', flow: true, width: mm(60), height: mm(80), placement: { anchor: { to: 'container', edge: 'top-left' } } }] }],
    };
    const text = `${JUSTIFIED.long}\n\n${JUSTIFIED.b}\n\n::::page{template="sheet"}\n${JUSTIFIED.long}\n::::\n`;
    const composed = build(text, config, true);
    expect(composed.pages.some((p) => p.composed)).toBe(true);
    const forecast = createLayoutAhead({ content: { editing: true }, config });
    const inFrame = text.lastIndexOf(JUSTIFIED.long) + 9;
    expect(forecast.edit(composed, text, { start: inFrame, end: inFrame, text: 'i' }).refused).toBe('alone');
    // The page of frames after the paragraph keeps the key it was laid
    // out from, as the build gives it.
    const { edit, after } = typed(text, 9, 'i');
    const next = given(forecast.edit(composed, text, edit));
    const built = build(after, config, true);
    expectSame(next.pages, built.pages, 'pages');
    expectSame(next.blocks, built.blocks, 'blocks');
  });

  it('an item of a list is laid out ahead, with its marker', () => {
    const at = markdown.indexOf(`- ${JUSTIFIED.a}`) + 3;
    const { edit, after } = typed(markdown, at, 'x');
    const next = given(ahead().edit(doc, markdown, edit));
    const built = build(after, JUSTIFIED.config, true);
    expectSame(next.pages, built.pages, 'pages');
    expectSame(next.blocks, built.blocks, 'blocks');
  });

  it('a paragraph of right-to-left text is, too', () => {
    const text = `${RIGHT_TO_LEFT.long}\n\n${RIGHT_TO_LEFT.b}`;
    const rtl = build(text, RIGHT_TO_LEFT.config, true);
    const { edit, after } = typed(text, 12, 'ن');
    const next = given(createLayoutAhead({ content: { editing: true }, config: RIGHT_TO_LEFT.config }).edit(rtl, text, edit));
    expectSame(next.pages, build(after, RIGHT_TO_LEFT.config).pages, 'pages');
  });
});
