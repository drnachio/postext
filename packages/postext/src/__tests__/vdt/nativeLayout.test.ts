import { describe, expect, it } from 'vitest';
import { missingAbilities, NativeLayout, nativeObstacle, textEdit } from '../../vdt/nativeLayout.js';
import { settingsWith } from '../../vdt/nativeContext.js';
import { resolveAllConfig } from '../../pipeline/config.js';
import { documentOfChanges, documentOfTree } from '../../vdt/nativeTree.js';
import { encodeCompactVdt } from '../../vdt/compact.js';
import { initMusicEngine } from '../../music/index.js';
import type { VDTDocument } from '../../vdt.js';
import { answers, recorder, tree } from './session.test-helper.js';

describe('NativeLayout', () => {
  it('looks for exercise styles only at a fence of at least three colons', () => {
    const { library, calls } = recorder(op => op === 'printedExerciseStyles' ? { styles: null } : answers(op));
    const session = library.session();
    try {
      for (const markdown of [':: exercise', ':'.repeat(100_000) + 'text']) settingsWith(session, { markdown }, {});
      expect(calls.filter(c => c.op === 'printedExerciseStyles')).toHaveLength(0);
      for (const markdown of [':::exercise', ':::::  solution']) settingsWith(session, { markdown }, {});
      expect(calls.filter(c => c.op === 'printedExerciseStyles')).toHaveLength(2);
    } finally {
      session.close();
    }
  });

  it('opens a document as a project of one chapter', () => {
    const { library, calls } = recorder(answers);
    const doc = new NativeLayout(library).document(
      { markdown: 'Hola.', metadata: { title: 'T' }, resources: [] },
      { locale: 'es', page: { dpi: 150 } },
    );
    const preset = JSON.parse(calls.find((c) => c.name === 'preset.json')!.payload);
    expect(preset).toMatchObject({ locale: 'es', chapters: [{ file: 'document.md' }], config: { page: { dpi: 150 } }, resources: [] });
    expect(calls.find((c) => c.name === 'document.md')!.payload).toBe('Hola.');
    expect(calls.find((c) => c.op === 'open')).toMatchObject({ kind: 'project', metadata: { title: 'T' } });
    expect(doc.config.page.dpi).toBe(150);
    expect(doc.metadata.title).toBe('T');
    expect(doc.blocks).toEqual([]);
  });

  it('opens a new revision when entering and leaving the editing view', () => {
    const { library, calls, ops } = recorder((op) => op === 'capabilities' ? { editingLayout: true } : answers(op));
    const layout = new NativeLayout(library);
    const markdown = 'A word ';
    layout.build({ markdown });
    layout.build({ markdown, editing: true });
    layout.build({ markdown: markdown + ' ', editing: true });
    layout.build({ markdown });
    const opens = calls.filter((c) => c.op === 'open');
    expect(opens.map((c) => c.editing)).toEqual([undefined, true, undefined]);
    expect(ops().filter((o) => o === 'edit')).toHaveLength(1);
    expect(ops().filter((o) => o === 'capabilities')).toHaveLength(1);
    layout.close();
  });

  it('does not silently compose a print view with an older module', () => {
    const { library, ops } = recorder((op) => op === 'capabilities' ? {} : answers(op));
    const layout = new NativeLayout(library);
    expect(() => layout.build({ markdown: 'A word ', editing: true })).toThrow(/editing layout/);
    expect(ops()).not.toContain('compose');
    layout.close();
  });

  it('sends a new state of the text as an edit, and opens again for other settings', () => {
    const { library, calls, ops } = recorder(answers);
    const layout = new NativeLayout(library);
    const config = { page: { dpi: 150 } };
    layout.build({ markdown: 'One line of text.' }, config);
    calls.length = 0;
    const build = layout.build({ markdown: 'One fine line of text.' }, { page: { dpi: 150 } });
    expect(build.reflow).toBe('paragraph');
    expect(calls[0]).toMatchObject({ op: 'edit', chapter: 0, start: 4, end: 4, unit: 'utf16', payload: 'fine ' });
    expect(ops()).toEqual(['edit', 'diagnostics', 'documentTree']);
    calls.length = 0;
    expect(layout.build({ markdown: 'One fine line of text.' }, { page: { dpi: 96 } }).reflow).toBeUndefined();
    expect(ops()).toContain('open');
    calls.length = 0;
    // Another text altogether is another document.
    layout.build({ markdown: 'Something else that was never here before.' }, { page: { dpi: 96 } });
    expect(ops()).toEqual(['closeDocument', 'file', 'file', 'open', 'compose', 'diagnostics', 'documentTree']);
  });

  it('reports the damaged paragraph of the last document and clears it on a fresh layout', () => {
    const { library } = recorder(answers);
    const layout = new NativeLayout(library);
    layout.document({ markdown: 'One line of text.' });
    layout.document({ markdown: 'One fine line of text.' });
    expect(layout.reflow).toBe('paragraph');
    expect(layout.changedBlock).toBe(0);
    layout.document({ markdown: 'One fine line of text.' }, { page: { dpi: 96 } });
    expect(layout.changedBlock).toBeUndefined();
    layout.close();
  });

  it('opens the document again when the session refuses the edit', () => {
    const { library, ops } = recorder((op) => {
      if (op === 'edit') throw new Error('no');
      return answers(op);
    });
    const layout = new NativeLayout(library);
    layout.build({ markdown: 'One line of text.' });
    expect(layout.build({ markdown: 'One line of the text.' }).reflow).toBeUndefined();
    expect(ops().filter((op) => op === 'open')).toHaveLength(2);
  });

  it('puts the open document where its book has it now', () => {
    const { library, calls, ops } = recorder((op) => (op === 'placeInBook' ? { revision: 2, composed: true } : answers(op)));
    const layout = new NativeLayout(library);
    const content = { markdown: 'One line of text.', continuation: { pageIndexOffset: 3 }, outline: [] };
    layout.build(content);
    expect(JSON.parse(calls.find((c) => c.name === 'preset.json')!.payload).start).toEqual({ pageIndexOffset: 3 });
    expect(JSON.parse(calls.find((c) => c.name === 'book.json')!.payload)).toEqual({ outline: [] });
    calls.length = 0;
    expect(layout.build({ ...content, continuation: { pageIndexOffset: 5 } }).reflow).toBe('publication');
    expect(calls[0]).toMatchObject({ op: 'placeInBook', start: { pageIndexOffset: 5 } });
    expect(ops()).not.toContain('open');
    // The same place again asks for nothing.
    calls.length = 0;
    expect(layout.build({ ...content, continuation: { pageIndexOffset: 5 } }).reflow).toBe('unchanged');
    expect(ops()).not.toContain('placeInBook');
  });

  it('lays a book of chapters in several styles out by runs, and any other in one document', () => {
    const { library, calls, ops } = recorder(answers);
    const markdown = '# One\n\nText.\n\n---\nchapterStyle: wide\n---\n\n# Two\n\nText.\n';
    const second = markdown.indexOf('---');
    const chapters = [{ start: 0, end: second }, { start: second, end: markdown.length }];
    const layout = new NativeLayout(library);
    expect(layout.book({ markdown, chapters }, {})).toBeUndefined();
    expect(ops()).toEqual([]);
    expect(layout.book({ markdown, chapters }, { chapterStyles: [{ id: 'other', config: {} }] })).toBeUndefined();
    const text = (value: number) => ({ bodyText: { fontSize: { value, unit: 'pt' as const } } });
    const wide = { id: 'wide', config: text(14) };
    expect(layout.book({ markdown, chapters }, { ...text(10), chapterStyles: [wide] })).toMatchObject({ doc: { pages: [] }, missingFonts: [] });
    const presets = calls.filter((c) => c.name === 'preset.json').map((c) => JSON.parse(c.payload).config);
    expect(presets.map((c) => c.bodyText.fontSize.value)).toEqual([10, 14]);
    expect(presets[1].chapterStyles).toEqual([{ id: 'wide', config: {} }]);
  });

  it('names the families set in another face', () => {
    const finding = { code: 'font-substitution', details: { family: 'Lora' } };
    const { library } = recorder((op) => (op === 'diagnostics' ? [finding, finding, { code: 'other' }] : answers(op)));
    expect(new NativeLayout(library).build({ markdown: 'x' }).missingFonts).toEqual(['Lora']);
  });
});

describe('the changes of a native tree', () => {
  const block = (id: string, at: number) => ({ id, type: 'paragraph', sourceStart: at, sourceEnd: at + 5, sourceMap: [at, at + 1], tocEntry: { headingSource: at }, lines: [{ sourceStart: at, segments: [{ width: 20, sourceStart: 20 }] }] });
  const page = (index: number, ...blocks: object[]) => ({ index, columns: [{ blocks }] });
  const bytes = (value: object) => encodeCompactVdt(value as VDTDocument);
  const config = resolveAllConfig({});

  it('keeps a simultaneous reading intact and shares the ink on a shifted page', () => {
    const base = documentOfTree(bytes({ metadata: {}, pages: [page(0, block('a', 0)), page(1, block('b', 10))] }), config);
    const before = JSON.stringify(base);
    const more = documentOfChanges(bytes({ metadata: {}, pages: [0, 1], moves: [{ at: 9, delta: 3 }] }), base, config, [], true);
    expect(JSON.stringify(base)).toBe(before);
    expect(more.pages[0]).toBe(base.pages[0]);
    expect(more.pages[1]).not.toBe(base.pages[1]);
    expect(more.blocks[1]!.sourceMap).toEqual([13, 14]);
    expect(more.blocks[1]!.lines[0]!.segments).toBe(base.blocks[1]!.lines[0]!.segments);
    const less = documentOfChanges(bytes({ metadata: {}, pages: [0, 1], moves: [{ at: 9, delta: -3 }] }), more, config, [], true);
    expect(less).toEqual(base);
    expect(more.blocks[1]!.sourceStart).toBe(13);
  });

  it('keeps the pages that did not change, and moves their places in the source', () => {
    const base = documentOfTree(bytes({ metadata: {}, pages: [page(0, block('a', 0)), page(1, block('b', 10)), page(2, block('c', 20))] }), config);
    const [first, , last] = base.pages;
    const doc = documentOfChanges(bytes({ metadata: { title: 'New' }, pages: [0, page(1, block('b2', 12)), 2], moves: [{ at: 15, delta: 3 }, { at: 40, delta: 7 }, { at: 22, delta: 1 }] }), base, config);
    expect(doc.pages[0]).toBe(first);
    expect(doc.pages[2]).toBe(last);
    expect(doc.metadata.title).toBe('New');
    expect('moves' in doc).toBe(false);
    // The width of a word is not a place, nor is anything else in it.
    expect(doc.pages[2]).toEqual({ ...page(2, { ...block('c', 24), lines: [{ sourceStart: 24, segments: [{ width: 20, sourceStart: 20 }] }] }) });
    expect(doc.blocks.map((b) => b.id)).toEqual(['a', 'b2', 'c']);
    expect(() => documentOfChanges(bytes({ pages: [7] }), doc, config)).toThrow(TypeError);
  });

  it('asks for them against the reading before, and for the whole tree after a new one', () => {
    let revision = 0;
    const { library, calls } = recorder((op) => {
      if (op === 'edit') return { revision: ++revision, reflow: 'region', damage: [] };
      return op === 'treeChanges' ? tree : answers(op);
    });
    const layout = new NativeLayout(library);
    const since = () => calls.filter((c) => c.op === 'treeChanges').map((c) => c.since);
    layout.document({ markdown: 'One line of text.' });
    layout.document({ markdown: 'One line of the text.' });
    layout.build({ markdown: 'One line of the texts.' });
    layout.document({ markdown: 'One line of the text.' });
    expect(since()).toEqual([undefined, 0, 1]);
    // Another reader took the changes: the next document is whole.
    expect(layout.build({ markdown: 'One line of the texts.' }, undefined, { changes: true }).partial).toBe(true);
    layout.document({ markdown: 'One line of the text.' });
    layout.document({ markdown: 'One line of the text.' }, { page: { dpi: 96 } });
    expect(since()).toEqual([undefined, 0, 1, 3, undefined, undefined]);
  });
});

describe('the scores of a native layout', () => {
  it('draws those that the session waits for', async () => {
    const markdown = '```abc\nX:1\nT:Air\nK:C\nCDEF|\n```';
    expect(nativeObstacle({ markdown })).toBe('scores without the music engine');
    await initMusicEngine();
    expect(nativeObstacle({ markdown })).toBeUndefined();
    const score = { format: 'abc', source: 'X:1\nT:Air\nK:C\nCDEF|', width: 400, staffSize: 24, musicFont: 'Bravura', textFont: 'EB Garamond', spacing: 1, barNumbers: 'none' };
    let waits = true;
    const { library, calls, ops } = recorder((op) => {
      if (op === 'engrave') waits = false;
      return op === 'scores' ? (waits ? [score] : []) : answers(op);
    });
    new NativeLayout(library).build({ markdown });
    expect(ops().slice(-8)).toEqual(['compose', 'scores', 'capabilities', 'engrave', 'compose', 'scores', 'diagnostics', 'documentTree']);
    const [drawn] = calls.find((c) => c.op === 'engrave')!.scores as { title: string; systems: { width: number; svg: string }[] }[];
    expect(drawn).toMatchObject({ format: 'abc', source: score.source, width: 400, staffSize: 24, title: 'Air' });
    expect(drawn!.systems).toHaveLength(1);
    expect(drawn!.systems[0]!.svg).toContain('<svg');
  });
});

describe('textEdit', () => {
  it('replaces what differs, a surrogate pair whole', () => {
    const apply = (before: string, after: string): void => {
      const edit = textEdit(before, after)!;
      expect(before.slice(0, edit.start) + edit.text + before.slice(edit.end)).toBe(after);
      for (const at of [edit.start, edit.end]) {
        expect(/[\ud800-\udbff]$/.test(before.slice(0, at)) && /^[\udc00-\udfff]/.test(before.slice(at))).toBe(false);
      }
      expect(() => encodeURIComponent(edit.text)).not.toThrow();
    };
    expect(textEdit('same', 'same')).toBeUndefined();
    expect(textEdit('aaa', 'aaaa')).toEqual({ start: 3, end: 3, text: 'a' });
    apply('a😀b', 'a😁b');
    apply('a😀b', 'a🤀b');
    apply('😀😀', '😀');
    apply('', '😀');
    apply('x😀', 'x');
  });
});

describe('missingAbilities', () => {
  it('names what a module of older sources cannot do', () => {
    const has = { treeChanges: true, closeDocument: true, fontMatching: true, fontRanges: true, bookContext: true };
    const { library } = recorder((op) => (op === 'capabilities' ? has : answers(op)));
    expect(missingAbilities(library)).toEqual(['placeInBook']);
  });
});

describe('nativeObstacle', () => {
  it('says what a document needs that the session does not have', () => {
    expect(nativeObstacle({ markdown: 'x', resources: [] })).toBeUndefined();
    expect(nativeObstacle({ markdown: 'x', outline: [], continuation: { pageIndexOffset: 4 } })).toBeUndefined();
    expect(nativeObstacle({ markdown: 'x', editing: true })).toBe('the editing layout');
    expect(nativeObstacle({ markdown: 'x', editing: true }, undefined, { editingLayout: true })).toBeUndefined();
  });
});
