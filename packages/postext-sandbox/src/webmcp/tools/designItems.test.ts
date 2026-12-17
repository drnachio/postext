import { describe, expect, it } from 'vitest';
import type { PostextConfig, Resource } from 'postext';
import { chapter, harness } from './testHarness.js';

// The Settings panel's actions beyond one setting (#1181): an agent renames
// and removes an item with its uses as the panel does.

const mm = (value: number) => ({ value, unit: 'mm' as const });

const CONFIG: PostextConfig = {
  calloutStyles: [{ id: 'note', name: 'Note' }, { id: 'caja', name: 'Caja', background: { hex: '#eeeeee', model: 'hex' } }, { id: 'hija', extends: 'caja' }],
  tableStyles: [{ id: 'plain' }],
  pageTemplates: [
    {
      id: 'tema',
      frames: [
        { name: 'texto', flow: true, placement: { anchor: { to: 'container', edge: 'top-left' } } },
        { name: 'caja', style: 'caja', placement: { anchor: { to: '#texto', edge: 'below' }, offset: { y: mm(6) } } },
      ],
      groups: [{ name: 'pila', kind: 'stack', frames: ['texto', 'caja'], gap: mm(4) }],
    },
  ],
};

const book = (config: PostextConfig = CONFIG, resources: Resource[] = []) => {
  const chapters = [
    chapter('a', 'Topic', '::::page{template="tema"}\n# Money\n\nWords here.\n\n:::frame{slot="caja"}\nBoxed.\n:::\n::::\n'),
    chapter('b', 'Boxes', '# Boxes\n\n:::callout{type="caja"}\nInside.\n:::\n'),
  ];
  return { chapters, markdown: chapters[0]!.markdown, config, resources };
};

describe('sandbox_manage_design rename_item', () => {
  it('renames a callout style in the fences, template frames and children', async () => {
    const { call, get } = harness(book());
    const done = await call('sandbox_manage_design', { action: 'rename_item', list: 'calloutStyles', id: 'caja', to: 'Box', wait: false });
    expect(done).toMatchObject({ renamed: 'caja', to: 'box', fencesRewritten: 1 });
    const config = get().config;
    expect(config.calloutStyles!.map((s) => s.id)).toEqual(['note', 'box', 'hija']);
    expect(config.calloutStyles![2]!.extends).toBe('box');
    expect(config.pageTemplates![0]!.frames![1]!.style).toBe('box');
    expect(get().chapters[1]!.markdown).toContain(':::callout{type="box"}');
  });

  it('carries a table style to the tables that use it', async () => {
    const table = { id: 't1', kind: 'table', table: { rows: [], styleId: 'plain' }, createdAt: 1, updatedAt: 1 } as unknown as Resource;
    const { call, get } = harness(book(CONFIG, [table]));
    const done = await call('sandbox_manage_design', { action: 'rename_item', list: 'tableStyles', id: 'plain', to: 'ruled', wait: false });
    expect(done).toMatchObject({ resourcesRewritten: 1, undoSteps: 2 });
    expect(get().config.tableStyles![0]!.id).toBe('ruled');
    expect((get().resources[0] as Resource & { table: { styleId: string } }).table.styleId).toBe('ruled');
  });

  it('renames a page template in its page fences, and a frame in its slots', async () => {
    const { call, get } = harness(book());
    await call('sandbox_manage_design', { action: 'rename_item', list: 'pageTemplates', id: 'tema', to: 'topic', wait: false });
    expect(get().config.pageTemplates![0]!.id).toBe('topic');
    expect(get().chapters[0]!.markdown).toContain('::::page{template="topic"}');
    const frame = await call('sandbox_manage_design', { action: 'rename_item', list: 'templateFrames', template: 'topic', id: 'caja', to: 'aside', wait: false });
    expect(frame).toMatchObject({ kind: 'frame', slotsRewritten: 1 });
    expect(get().config.pageTemplates![0]!.frames!.map((f) => f.name)).toEqual(['texto', 'aside']);
    expect(get().markdown).toContain(':::frame{slot="aside"}');
    const group = await call('sandbox_manage_design', { action: 'rename_item', list: 'templateFrames', template: 'topic', id: 'pila', to: 'stack', wait: false });
    expect(group).toMatchObject({ kind: 'group' });
    expect(get().config.pageTemplates![0]!.groups![0]!.name).toBe('stack');
  });

  it('refuses a taken id and an unknown item, changing nothing', async () => {
    const { call, get } = harness(book());
    expect((await call('sandbox_manage_design', { action: 'rename_item', list: 'calloutStyles', id: 'caja', to: 'note' })).error).toMatch(/taken/);
    expect((await call('sandbox_manage_design', { action: 'rename_item', list: 'tableStyles', id: 'nope', to: 'x' })).error).toMatch(/Its ids: plain/);
    expect(get().config).toBe(CONFIG);
  });

  it('moves the cast with a balloon style', async () => {
    const comics: PostextConfig['comics'] = { balloonStyles: [{ id: 'grito', name: 'Grito', dash: true }], cast: [{ id: 'ben', balloonStyle: 'grito' }] };
    const { call, get } = harness(book({ ...CONFIG, comics }));
    expect(await call('sandbox_manage_design', { action: 'rename_item', list: 'comics.balloonStyles', id: 'grito', to: 'yell', wait: false })).toMatchObject({ to: 'yell' });
    expect(get().config.comics!.balloonStyles![0]!.id).toBe('yell');
    expect(get().config.comics!.cast![0]!.balloonStyle).toBe('yell');
    await call('sandbox_manage_design', { action: 'remove_item', list: 'comics.balloonStyles', id: 'yell', wait: false });
    expect(get().config.comics?.cast?.[0]?.balloonStyle).toBeUndefined();
  });

  it('renames and removes characterStyles, diagramThemes, dieCuts.shapes and fontVariations', async () => {
    const extended: PostextConfig = {
      characterStyles: [{ id: 'term', name: 'Term', italic: true }],
      diagramThemes: [{ id: 'slate', name: 'Slate', extends: 'book' }, { id: 'slate-dark', extends: 'slate' }],
      diagrams: { theme: 'slate' },
      dieCuts: {
        shapes: [{ id: 'win', shape: 'roundRect', x: mm(10), y: mm(10), width: mm(20), height: mm(20) }],
        pages: [{ pages: '1,3', die: 'win' }],
      },
      fontVariations: [{ name: 'Inter Narrow', family: 'Inter', axes: { wdth: 75 } }],
    };
    const { call, get } = harness(book(extended));

    // characterStyles
    expect(await call('sandbox_manage_design', { action: 'rename_item', list: 'characterStyles', id: 'term', to: 'Key Term', wait: false })).toMatchObject({ renamed: 'term', to: 'key-term' });
    expect(get().config.characterStyles![0]!.id).toBe('key-term');
    await call('sandbox_manage_design', { action: 'remove_item', list: 'characterStyles', id: 'key-term', wait: false });
    expect(get().config.characterStyles).toBeUndefined();

    // diagramThemes (retargets extends and diagrams.theme, refuses built-in id)
    expect((await call('sandbox_manage_design', { action: 'rename_item', list: 'diagramThemes', id: 'slate', to: 'book', wait: false })).error).toMatch(/taken/);
    const dt = await call('sandbox_manage_design', { action: 'rename_item', list: 'diagramThemes', id: 'slate', to: 'ocean', wait: false });
    expect(dt).toMatchObject({ renamed: 'slate', to: 'ocean', defaultThemeUpdated: true });
    expect(get().config.diagramThemes!.map((t) => [t.id, t.extends])).toEqual([['ocean', 'book'], ['slate-dark', 'ocean']]);
    expect(get().config.diagrams?.theme).toBe('ocean');
    await call('sandbox_manage_design', { action: 'remove_item', list: 'diagramThemes', id: 'slate-dark', wait: false });
    expect(get().config.diagramThemes!.map((t) => t.id)).toEqual(['ocean']);

    // dieCuts.shapes (retargets placements on rename, drops placements on remove)
    const dc = await call('sandbox_manage_design', { action: 'rename_item', list: 'dieCuts.shapes', id: 'win', to: 'peephole', wait: false });
    expect(dc).toMatchObject({ renamed: 'win', to: 'peephole', placementsRewritten: 1 });
    expect(get().config.dieCuts?.shapes![0]!.id).toBe('peephole');
    expect(get().config.dieCuts?.pages![0]!.die).toBe('peephole');
    const dcDel = await call('sandbox_manage_design', { action: 'remove_item', list: 'dieCuts.shapes', id: 'peephole', wait: false });
    expect(dcDel).toMatchObject({ removed: 'peephole', placementsRemoved: 1 });
    expect(get().config.dieCuts).toBeUndefined();

    // fontVariations (matched by name)
    const fv = await call('sandbox_manage_design', { action: 'rename_item', list: 'fontVariations', id: 'Inter Narrow', to: 'Inter Condensed', wait: false });
    expect(fv).toMatchObject({ renamed: 'Inter Narrow', to: 'Inter Condensed' });
    expect(get().config.fontVariations![0]!.name).toBe('Inter Condensed');
    await call('sandbox_manage_design', { action: 'remove_item', list: 'fontVariations', id: 'Inter Condensed', wait: false });
    expect(get().config.fontVariations).toBeUndefined();
  });
});

describe('sandbox_manage_design remove_item', () => {
  it('hands a removed callout style\'s look to its children', async () => {
    const { call, get } = harness(book());
    const done = await call('sandbox_manage_design', { action: 'remove_item', list: 'calloutStyles', id: 'caja', wait: false });
    expect(done.childrenTookItsLook).toEqual(['hija']);
    const hija = get().config.calloutStyles!.find((s) => s.id === 'hija')!;
    expect(hija.extends).toBeUndefined();
    expect(hija.background).toMatchObject({ hex: '#eeeeee' });
  });

  it('leaves the colours a palette entry gave, unlinked', async () => {
    const config: PostextConfig = {
      colorPalette: [{ id: 'ink', name: 'Ink', value: { hex: '#123456', model: 'hex' } }],
      bodyText: { color: { hex: '#000000', model: 'hex', paletteId: 'ink' } },
    };
    const { call, get } = harness(book(config));
    await call('sandbox_manage_design', { action: 'remove_item', list: 'colorPalette', id: 'ink', wait: false });
    expect(get().config.colorPalette).toBeUndefined();
    expect(get().config.bodyText!.color).toEqual({ hex: '#123456', model: 'hex' });
  });
});

describe('language_defaults', () => {
  it('lists the Chinese rows, then applies them as one step', async () => {
    const { call, get } = harness(book({}));
    const listed = await call('sandbox_get_config', { action: 'language_defaults', language: 'chinese', locale: 'zh-Hans', vertical: false });
    expect(listed.rows.length).toBeGreaterThan(3);
    expect(listed.rows.find((r: { id: string }) => r.id === 'locale')).toMatchObject({ required: true, applies: true });
    expect(get().config).toEqual({});
    const applied = await call('sandbox_manage_design', { action: 'language_defaults', language: 'chinese', locale: 'zh-Hans', vertical: false, wait: false });
    expect(applied.undoSteps).toBe(1);
    expect(get().config.locale).toBe('zh-Hans');
    await call('sandbox_undo');
    expect(get().config.locale).toBeUndefined();
  });

  it('refuses the Arabic list for a book in another language', async () => {
    const { call } = harness(book({ locale: 'en' }));
    expect((await call('sandbox_get_config', { action: 'language_defaults', language: 'arabic' })).error).toMatch(/Arabic-script language/);
  });
});

describe('save_layout_as_template', () => {
  it('makes a template from a laid composed page', async () => {
    const { call, get } = harness(book());
    const done = await call('sandbox_manage_design', { action: 'save_layout_as_template', chapter: 1 });
    expect(done).toMatchObject({ template: 'tema-layout', from: 'tema', page: 1, undoSteps: 1 });
    const made = get().config.pageTemplates!.find((t) => t.id === 'tema-layout')!;
    expect(made.frames!.map((f) => f.name)).toContain('texto');
    expect((await call('sandbox_manage_design', { action: 'save_layout_as_template', chapter: 2 })).error).toMatch(/no composed page/);
  });
});

describe('print_profile', () => {
  it('refuses a file that is no ICC profile', async () => {
    const { call, get } = harness(book({}));
    const refused = await call('sandbox_manage_design', { action: 'print_profile', file: { base64: btoa('not a profile at all, just some words'), fileName: 'x.icc' } });
    expect(refused.error).toMatch(/not an ICC profile|not a CMYK/);
    expect(get().config.print).toBeUndefined();
  });

  it('takes the custom profile away', async () => {
    const { call, get } = harness(book({ print: { outputProfile: 'custom', customProfile: { name: 'Press', fileId: 'f1' } } }));
    await call('sandbox_manage_design', { action: 'print_profile', remove: true, wait: false });
    expect(get().config.print).toBeUndefined();
  });
});
