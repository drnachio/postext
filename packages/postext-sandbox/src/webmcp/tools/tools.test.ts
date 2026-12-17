import { describe, expect, it } from 'vitest';
import type { Warning } from '../../warnings/types.js';
import { migrateTextToMarkdown, normalizeChapterGfm, readArticleMetadata, writeArticleMetadata } from './v2/textActions.js';
import { chapter, harness } from './testHarness.js';

describe('the Sandbox tools', () => {
  it('are named apart, described, and take an object', () => {
    const { tools, list } = harness();
    expect(tools.size).toBe(27);
    expect(tools.size).toBe(list.length);
    expect(list[0]!.name).toBe('sandbox_get_state');
    for (const tool of tools.values()) {
      expect(tool.name).toMatch(/^sandbox_[a-z_]+$/);
      expect(tool.description.length).toBeGreaterThan(60);
      expect(tool.inputSchema.type).toBe('object');
      expect(tool.inputSchema.additionalProperties).toBe(false);
    }
    // What cannot be taken back says so.
    expect([...tools.values()].filter((t) => t.annotations?.consequentialHint).map((t) => t.name).sort()).toEqual([
      'sandbox_delete', 'sandbox_replace_book',
    ]);
  });

  it('say what is open', async () => {
    const { call } = harness();
    const s = await call('sandbox_get_state');
    expect(s.ok).toBe(true);
    expect(s.book).toEqual({ kind: 'sample', id: 'guide', name: 'Guide' });
    expect(s.chapters.map((c: { title: string }) => c.title)).toEqual(['Opening', 'Second']);
    expect(s.chapters[0].onScreen).toBe(true);
    expect(s.view).toMatchObject({ viewer: 'canvas', panel: 'none', scope: 'chapter', chapter: 1 });
  });

  it('aligns sandbox_get_state warnings count with Checks panel and reports configScope, editingChapterStyle and conditions', async () => {
    const noteWarning: Warning = { id: 'n1', payload: { kind: 'gfmConverted', construct: 'table' } };
    const realWarning: Warning = { id: 'w1', payload: { kind: 'storageUnavailable' } };
    const { call } = harness(
      {
        config: {
          conditions: { active: 'web', review: true },
          chapterStyles: [{ id: 'notes', name: 'Notes', config: {} }],
        },
        configLayers: { shared: {}, scope: 'all' },
        editingChapterStyle: 'notes',
      },
      { getWarnings: () => [noteWarning, realWarning] },
    );
    const s = await call('sandbox_get_state');
    expect(s.warnings).toBe(1);
    expect(s.configScope).toBe('all');
    expect(s.editingChapterStyle).toBe('notes');
    expect(s.conditions).toEqual({ active: 'web', review: true });
  });

  it('reads and writes article metadata, normalises GFM, and migrates text to Markdown via exported helpers', async () => {
    const md = '---\narticle:\n  title: Initial Paper\n  doi: 10.1234/example\n  customNote: keep-me\n---\n\n# Paper\n\n| A | B |\n| - | - |\n| 1 | 2 |\n';
    const { host, get, tools } = harness({ chapters: [chapter('a', 'Paper', md)], markdown: md });

    // readArticleMetadata / writeArticleMetadata
    const read = readArticleMetadata(host);
    expect(read.valid).toBe(true);
    expect(read.article).toMatchObject({ title: 'Initial Paper', doi: '10.1234/example', customNote: 'keep-me' });

    const written = await writeArticleMetadata(host, {
      article: { title: 'Updated Paper', authors: [{ name: { given: 'Ada', family: 'Lovelace' }, orcid: '0000-0002-1825-0097' }] },
      wait: false,
    });
    expect(written.changed).toBe(true);
    expect(written.valid).toBe(true);
    expect(written.article).toMatchObject({ title: 'Updated Paper', doi: '10.1234/example', customNote: 'keep-me' });
    expect(get().markdown).toContain('Updated Paper');

    // normalizeChapterGfm
    const preview = await normalizeChapterGfm(host, { dryRun: true });
    expect(preview).toMatchObject({ changed: false, dryRun: true, tables: 1 });
    const norm = await normalizeChapterGfm(host, { wait: false });
    expect(norm).toMatchObject({ changed: true, tables: 1 });
    expect((norm.addedResources as string[]).length).toBe(1);
    expect(get().resources).toHaveLength(1);
    expect(get().markdown).toContain('::resource{id=');

    // migrateTextToMarkdown (unchanged book reports changed: false)
    const mig = await migrateTextToMarkdown(host, { dryRun: true });
    expect(mig).toMatchObject({ changed: false, dryRun: true, wouldChange: false });

    // sandbox_render_page schema accepts finishes
    const renderPageSchema = tools.get('sandbox_render_page')!.inputSchema;
    expect(renderPageSchema.properties?.finishes).toMatchObject({ type: 'string', enum: ['flat', 'sheen', 'map'] });
  });

  it('read a chapter by its position, title or id, in parts', async () => {
    const { call } = harness();
    expect((await call('sandbox_read_text', { chapter: 2 })).text).toMatch(/^1\t# Second\n2\t\n3\tPrint typography/);
    expect((await call('sandbox_read_text', { chapter: 'second', fromLine: 1, toLine: 1, plain: true })).text).toBe('# Second');
    expect((await call('sandbox_read_text', { chapter: 'b' })).title).toBe('Second');
    expect((await call('sandbox_read_text', { chapter: 7 })).error).toMatch(/No chapter 7\. The book has 2: 1\. Opening; 2\. Second\./);
  });

  it('edit the text exactly, or not at all', async () => {
    const { call, get } = harness();
    const done = await call('sandbox_edit_text', { edits: [{ find: 'The last words of the opening.', replace: 'New last words.' }], wait: false });
    expect(done).toMatchObject({ ok: true, chapter: 1, changed: true, laidOut: false });
    expect(get().markdown).toContain('New last words.');
    expect(get().chapters[0]!.markdown).toBe(get().markdown);
    const refused = await call('sandbox_edit_text', { chapter: 2, edits: [{ find: '# Second', replace: '# Two' }, { find: 'typography', replace: 'x' }], wait: false });
    expect(refused.error).toMatch(/Edit 2: the text to find occurs 4 times/);
    expect(get().chapters[1]!.markdown).toContain('# Second');
    await call('sandbox_edit_text', { action: 'write', chapter: 2, markdown: '# Rewritten\n', wait: false });
    expect(get().chapters[1]!.markdown).toBe('# Rewritten\n');
  });

  it('arrange the chapters', async () => {
    const { call, get } = harness();
    const added = await call('sandbox_manage_chapters', { action: 'add', title: 'Appendix', markdown: '# Appendix\n', position: 1, wait: false });
    expect(added.added).toBe(1);
    expect(get().chapters.map((c) => c.title)).toEqual(['Appendix', 'Opening', 'Second']);
    await call('sandbox_manage_chapters', { action: 'move', chapter: 'Appendix', position: 3, wait: false });
    await call('sandbox_manage_chapters', { action: 'rename', chapter: 3, title: 'Notes' });
    expect(get().chapters.map((c) => c.title)).toEqual(['Opening', 'Second', 'Notes']);
    await call('sandbox_manage_chapters', { action: 'split', chapter: 1, before: 'The last words', wait: false });
    expect(get().chapters).toHaveLength(4);
    expect(get().chapters[1]!.markdown).toMatch(/^The last words/);
    await call('sandbox_manage_chapters', { action: 'merge_with_previous', chapter: 2, wait: false });
    expect(get().chapters.map((c) => c.title)).toEqual(['Opening', 'Second', 'Notes']);
    expect((await call('sandbox_delete', { kind: 'chapter', chapter: 'Notes', wait: false })).removed).toBe(3);
    expect((await call('sandbox_manage_chapters', { action: 'rename', chapter: 1 })).error).toBe('rename needs a title.');
  });

  it('read and change the design by path, and say what a change did', async () => {
    const { call, get } = harness();
    const read = await call('sandbox_get_config', { path: 'page.width' });
    expect(read).toMatchObject({ set: { value: 120, unit: 'mm' }, effective: { value: 120, unit: 'mm' } });
    // A setting the book does not store still has a value.
    const size = await call('sandbox_get_config', { path: 'bodyText.fontSize' });
    expect(size.set).toBeNull();
    expect(size.effective).toMatchObject({ unit: 'pt' });
    // An item of a list by its position: the answer names it by what tells it apart.
    expect(await call('sandbox_get_config', { path: 'headings.levels[1].level' })).toMatchObject({ path: 'headings.levels[level=2].level', set: null, effective: 2 });
    // The sections the engine only resolves for a book that sets them.
    expect((await call('sandbox_get_config', { path: 'print.preflight' })).effective).toBeTypeOf('object');

    const set = await call('sandbox_set_config', { changes: [{ path: 'bodyText.fontSize', value: { value: 14, unit: 'pt' } }], wait: false });
    expect(set.changed).toEqual([{ path: 'bodyText.fontSize', from: null, to: { value: 14, unit: 'pt' }, effective: { from: size.effective, to: { value: 14, unit: 'pt' } } }]);
    expect(get().config.bodyText?.fontSize).toEqual({ value: 14, unit: 'pt' });
    expect((await call('sandbox_set_config', { changes: [{ path: 'bodyText.fontSize', value: { value: 14, unit: 'pt' } }] })).changed).toEqual([]);

    // Taken back with the value it had: null removes the setting.
    await call('sandbox_set_config', { changes: [{ path: 'bodyText.fontSize', value: null }], wait: false });
    expect(get().config.bodyText).toBeUndefined();

    const patched = await call('sandbox_set_config', { patch: { page: { width: { value: 130 } }, layout: { columnCount: 2 } }, wait: false });
    expect(patched.changed.map((c: { path: string }) => c.path)).toEqual(['page.width.value', 'layout.columnCount']);
    expect(get().config.page?.width).toEqual({ value: 130, unit: 'mm' });

    expect((await call('sandbox_set_config', { changes: [{ path: 'bodyTxt.fontSize', value: 1 }] })).error).toMatch(/"bodyTxt" is not a section/);
    const misspelt = await call('sandbox_set_config', { changes: [{ path: 'bodyText.fontSise', value: 1 }], wait: false });
    expect(misspelt.notes[0]).toMatch(/"fontSise" is not among the settings the engine resolves under bodyText/);
  });

  it('change a setting the book does not store without moving the rest of the design', async () => {
    const { call, get } = harness();
    // A part of a length the book does not store, a number for a length, a text for a colour.
    const done = await call('sandbox_set_config', {
      changes: [
        { path: 'page.margins.top.value', value: 3 },
        { path: 'bodyText.fontSize', value: 11 },
        { path: 'layout.gutterWidth', value: '6mm' },
        { path: 'bodyText.color', value: '#123' },
      ],
      wait: false,
    });
    expect(done.ok).toBe(true);
    expect(get().config.page?.margins?.top).toEqual({ value: 3, unit: 'cm' });
    expect(get().config.bodyText).toMatchObject({ fontSize: { value: 11, unit: 'pt' }, color: { hex: '#112233', model: 'hex' } });
    expect(get().config.layout?.gutterWidth).toEqual({ value: 6, unit: 'mm' });
    expect(done.notes.join(' ')).toMatch(/page\.margins\.top was not among the book's own settings/);

    // One heading level, by its position in the list an agent sees.
    const level = await call('sandbox_set_config', { changes: [{ path: 'headings.levels[2].italic', value: true }], wait: false });
    expect(level.changed).toEqual([{ path: 'headings.levels[level=3].italic', from: null, to: true, effective: { from: false, to: true } }]);
    expect(get().config.headings?.levels).toEqual([{ level: 3, italic: true }]);
    expect((await call('sandbox_get_config', { path: 'headings.levels[level=2].italic' })).effective).toBe(false);

    // One element of the running head: the others stay.
    const head = await call('sandbox_set_config', { changes: [{ path: 'header.elements[id=titleOdd].italic', value: true }], wait: false });
    expect(head.ok).toBe(true);
    expect(get().config.header?.elements?.map((e) => e.id)).toEqual(['titleOdd', 'chapterEven', 'rule']);
    expect(head.followed).toBeUndefined();
  });

  it('say what followed a change, and what the engine made of a value', async () => {
    const { call } = harness();
    const weight = await call('sandbox_set_config', { changes: [{ path: 'bodyText.fontWeight', value: 500 }], wait: false });
    expect(weight.followed.map((f: { path: string }) => f.path)).toContain('calloutStyles[id=note].body.fontWeight');
    expect(weight.followed.find((f: { path: string }) => f.path === 'calloutStyles[id=note].body.fontWeight')).toMatchObject({ from: 400, to: 500 });
    // A value past the setting's limit is stored, and the answer says what it resolves to.
    const scale = await call('sandbox_set_config', { changes: [{ path: 'layout.floatShrink.minScale', value: 1.5 }], wait: false });
    expect(scale.notes.join(' ')).toMatch(/layout\.floatShrink\.minScale: stored as 1\.5, but the engine resolves/);
  });

  it('refuse a value of the wrong shape and a configuration the engine cannot resolve', async () => {
    const { call, get } = harness();
    const before = get().config;
    expect((await call('sandbox_set_config', { changes: [{ path: 'bodyText.hyphenation.enabled', value: 'no' }] })).error).toMatch(/bodyText\.hyphenation\.enabled takes true or false, and the value given is a string/);
    expect((await call('sandbox_set_config', { changes: [{ path: 'layout.columnCount', value: [2] }] })).error).toMatch(/layout\.columnCount takes a number, and the value given is a list/);
    expect((await call('sandbox_set_config', { changes: [{ path: 'page.width', value: 'wide' }] })).error).toMatch(/page\.width is a length/);
    // A running head whose element has no placement cannot be laid out.
    const broken = await call('sandbox_set_config', { patch: { header: { elements: [{ id: 'x', kind: 'text' }] } } });
    expect(broken.error).toMatch(/the engine cannot resolve the configuration with it .* Nothing was changed\./);
    expect(get().config).toBe(before);
  });

  it('put a whole configuration in place', async () => {
    const { call, get } = harness();
    const done = await call('sandbox_set_config', { replace: { type: 'postext-config', version: 1, configVersion: 99, config: { layout: { columnCount: 2 } } }, wait: false });
    expect(done.changed.map((c: { path: string }) => c.path)).toEqual(['page', 'layout']);
    expect(get().config).toMatchObject({ layout: { columnCount: 2 } });
    expect(get().config.page).toBeUndefined();
    expect((await call('sandbox_set_config', { replace: { nonsense: 1 } })).error).toMatch(/"nonsense" is not a section/);
    expect((await call('sandbox_set_config', { replace: {}, patch: {} })).error).toMatch(/give it alone/);
  });

  it('find a setting from a word', async () => {
    const { call } = harness();
    const found = await call('sandbox_get_config', { action: 'find', query: 'orphans' });
    expect(found.paths.map((p: { path: string }) => p.path)).toContain('bodyText.avoidOrphans');
    expect(found.sections.some((s: { configKeys: string[] }) => s.configKeys.includes('bodyText'))).toBe(true);
  });

  it('put the pages into words, and find the page a passage is on', async () => {
    const { call } = harness();
    const outline = await call('sandbox_inspect', { target: 'pages', chapter: 1 });
    expect(outline.chapterPages).toBeGreaterThan(1);
    expect(outline.pages[0]).toMatchObject({ position: 1, label: '1', blank: false });
    const detail = await call('sandbox_inspect', { target: 'pages', chapter: 1, position: 1 });
    const page = detail.pages[0];
    expect(page.blocks[0]).toMatchObject({ type: 'heading', level: 1, text: 'Opening' });
    expect(page.sizeMm).toEqual([120, 180]);
    expect(page.columns[0].fill).toBeGreaterThan(0.5);
    expect((await call('sandbox_inspect', { target: 'pages', chapter: 1, position: 99 })).error).toMatch(/position 99 is not one of them/);

    const where = await call('sandbox_read_text', { action: 'search', query: 'last words', pages: true });
    expect(where.matches).toHaveLength(1);
    expect(where.matches[0].pagePositions).toEqual([outline.chapterPages]);
  });

  it('keep a table as a resource, and take it away', async () => {
    const { call, get } = harness();
    const saved = await call('sandbox_save_resource', { caption: 'Sizes', table: { rows: [['Size', 'Use'], ['A5', 'Novels']] }, wait: false });
    expect(saved).toMatchObject({ ok: true, id: 'sizes', created: true, use: '::resource{id="sizes"}' });
    expect(get().resources[0]!.table!.model.rows[0]![0]).toEqual({ content: 'Size', isHeader: true });
    await call('sandbox_save_resource', { id: 'sizes', caption: '', note: 'ISO 216', wait: false });
    expect(get().resources[0]).toMatchObject({ note: 'ISO 216', kind: 'table' });
    expect(get().resources[0]!.caption).toBeUndefined();
    expect((await call('sandbox_list_assets', { kind: 'resources', id: 'sizes' })).rows).toEqual([['Size', 'Use'], ['A5', 'Novels']]);
    expect((await call('sandbox_save_resource', { caption: 'Nothing' })).error).toMatch(/needs an image, an svg source or a table/);
    expect((await call('sandbox_delete', { kind: 'resource', id: 'sizes', wait: false })).deleted).toBe('sizes');
    expect(get().resources).toEqual([]);
  });

  it('change how the book is shown', async () => {
    const { call, get } = harness();
    const view = await call('sandbox_set_view', { viewer: 'html', panel: 'config', scope: 'book', epubLayout: 'fixed', guides: { baselineGrid: true, looseLines: true, looseLineThreshold: 2 } });
    expect(view.view).toMatchObject({ viewer: 'html', panel: 'config', scope: 'book', epubLayout: 'fixed', guides: { baselineGrid: true, looseLines: true, looseLineThreshold: 2 } });
    expect(get().config.debug?.looseLineHighlight).toEqual({ enabled: true, threshold: 2 });
    expect((await call('sandbox_set_view', { zoom: 2 })).error).toMatch(/zoom is a setting of the canvas viewer, and the viewer is html/);
    expect((await call('sandbox_set_view', { resource: 'nope' })).error).toMatch(/No resource with id "nope"/);
  });
});
