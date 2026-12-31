import { describe, expect, it, vi } from 'vitest';
import type { VDTDocument } from 'postext';
import { chapter, harness } from '../testHarness.js';
import { exportCoverProfiles, importCoverProfiles } from './coverTools.js';

// #1669: the print cover for an agent — the sheet read, the cover's text
// written as a step of the history.

const book = () => {
  const chapters = [chapter('a', 'Opening', '---\ntitle: The Book\nauthor: Someone\n---\n\n# Opening\n\nSome words here.\n')];
  return { chapters, markdown: chapters[0]!.markdown };
};
const withVersion = { production: { versions: [{ id: 'pb', name: 'Paperback', binding: 'perfect' }] } };

describe('the cover tools', () => {
  it('say how to add a version when the book has none', async () => {
    const { call } = harness(book());
    expect((await call('sandbox_list_assets', { kind: 'cover' })).error).toMatch(/no print version.*production\.versions/);
  });

  it('read the sheet of a version: its size, spine, panels and slots', async () => {
    const { call } = harness({ ...book(), config: withVersion as never });
    const got = await call('sandbox_list_assets', { kind: 'cover' });
    expect(got).toMatchObject({ version: 'pb', sheet: 'cover', sheets: ['cover'] });
    expect(got.size.widthMm).toBeGreaterThan(2 * got.zones.find((z: { name: string }) => z.name === 'front').widthMm);
    expect(got.zones.map((z: { name: string }) => z.name)).toEqual(expect.arrayContaining(['front', 'back', 'spine']));
    expect(got.slots).toEqual(expect.arrayContaining([{ slot: 'back', text: null }]));
    expect((await call('sandbox_list_assets', { kind: 'cover', version: 'hc' })).error).toMatch(/No version "hc".*pb/);
  });

  it('write a slot\'s text as one step of the history, and refuse a slot the sheet has not', async () => {
    const { call, get } = harness({ ...book(), config: withVersion as never });
    const done = await call('sandbox_edit_cover', { action: 'write_text', slot: 'back', text: 'A *blurb* for the back.' });
    expect(done.slots).toEqual(expect.arrayContaining([{ slot: 'back', text: 'A *blurb* for the back.' }]));
    expect(get().coverMarkdown).toContain(':::frame{slot="back"}');
    expect((await call('sandbox_edit_cover', { action: 'write_text', slot: 'pastedown', text: 'x' })).error).toMatch(/no slot "pastedown"/);
    const undone = await call('sandbox_undo', { wait: false });
    expect(undone.undone).toEqual({ kind: 'cover' });
    expect(get().coverMarkdown ?? '').not.toContain('blurb');
  });

  it('read the versions and the cover\'s design written through sandbox_set_config', async () => {
    const { call } = harness(book());
    const set = await call('sandbox_set_config', { patch: {
      production: { versions: [{ id: 'pb', name: 'Paperback', binding: 'perfect', isbn: '978-0-306-40615-7' }, { id: 'hc', name: 'Hardcover', binding: 'case-flat' }] },
      cover: { textBoxes: [{ name: 'quote', rect: { x: 20, y: 30, width: 80, height: 40 } }] },
    }, wait: false });
    expect(set.error).toBeUndefined();
    const got = await call('sandbox_list_assets', { kind: 'cover', version: 'hc' });
    expect(got.versions).toEqual([
      { id: 'pb', name: 'Paperback', binding: 'perfect', isbn: '978-0-306-40615-7' },
      { id: 'hc', name: 'Hardcover', binding: 'case-flat' },
    ]);
    expect(got.version).toBe('hc');
    expect(got.sheets).toEqual(['cover', 'endpaperFront', 'endpaperBack']);
    expect(got.slots.map((s: { slot: string }) => s.slot)).toContain('quote');
    expect(got.items).toEqual(expect.arrayContaining([expect.objectContaining({ layer: 'textBoxes', id: 'quote', rectMm: { x: 20, y: 30, width: 80, height: 40 } })]));
  });

  // #1673: a design and text per sheet, the collection's catalogue.
  const hardcover = { production: { versions: [{ id: 'hc', name: 'Hardcover', binding: 'case-flat', flaps: true, caseMaterial: 'cloth' }] }, cover: { background: { hex: '#ffffff', model: 'hex' }, image: { resourceId: 'art' } } };

  it('give the case a design of its own, edit it apart from the book’s and go back', async () => {
    const { call, get } = harness({ ...book(), config: hardcover as never });
    const before = await call('sandbox_list_assets', { kind: 'cover' });
    expect(before.sheets).toEqual(['cover', 'jacket', 'endpaperFront', 'endpaperBack']);
    expect(before.design).toEqual({ uses: 'book', choices: ['case'] });
    const own = await call('sandbox_edit_cover', { action: 'sheet_design', design: 'own', patch: { image: null, background: { hex: '#24452f', model: 'hex' } } });
    expect(own.uses).toBe('case');
    expect(own.design).toEqual({ background: { hex: '#24452f', model: 'hex' } });
    expect(get().config.cover!.image).toEqual({ resourceId: 'art' });
    expect((await call('sandbox_list_assets', { kind: 'cover', sheet: 'jacket' })).design.uses).toBe('book');
    const endpaper = await call('sandbox_edit_cover', { action: 'sheet_design', sheet: 'endpaperFront', design: 'endpapers' });
    expect(endpaper).toMatchObject({ uses: 'endpapers', choices: ['endpaperFront', 'endpapers'] });
    expect((await call('sandbox_edit_cover', { action: 'sheet_design', design: 'own', sheet: 'jacket', version: 'hc' })).uses).toBe('jacket');
    expect(Object.keys(get().config.cover!.sheets!)).toEqual(['case', 'endpapers', 'jacket']);
    const back = await call('sandbox_edit_cover', { action: 'sheet_design', design: 'book' });
    expect(back.uses).toBe('book');
    expect(get().config.cover!.sheets!.case).toBeUndefined();
    const undone = await call('sandbox_undo', { wait: false });
    expect(undone.undone).toMatchObject({ kind: 'design' });
    expect(get().config.cover!.sheets!.case).toBeDefined();
  });

  it('refuse an own design or text on a paperback’s cover', async () => {
    const { call } = harness({ ...book(), config: withVersion as never });
    expect((await call('sandbox_edit_cover', { action: 'sheet_design', design: 'own' })).error).toMatch(/book's cover itself/);
    expect((await call('sandbox_edit_cover', { action: 'write_text', slot: 'back', text: 'x', thisSheetOnly: true })).error).toMatch(/shared ones/);
  });

  it('write a text for the case alone beside the shared one', async () => {
    const { call, get } = harness({ ...book(), config: hardcover as never });
    await call('sandbox_edit_cover', { action: 'write_text', slot: 'front', text: 'Shared front' });
    const done = await call('sandbox_edit_cover', { action: 'write_text', slot: 'front', text: 'Stamped title', thisSheetOnly: true });
    expect(done.slots).toEqual(expect.arrayContaining([{ slot: 'front', text: 'Shared front', sheetText: 'Stamped title' }]));
    expect(get().coverMarkdown).toContain(':::frame{slot="front" sheet="case"}');
    const jacket = await call('sandbox_list_assets', { kind: 'cover', sheet: 'jacket' });
    expect(jacket.slots).toEqual(expect.arrayContaining([{ slot: 'front', text: 'Shared front' }]));
  });

  it('write the catalogue and the volume, and refuse a volume or picture the book has not', async () => {
    const { call, get } = harness({ ...book(), config: hardcover as never });
    const set = await call('sandbox_edit_cover', {
      action: 'set_collection',
      name: 'Series',
      catalogue: [{ id: 'one', title: 'One' }, { id: 'two', title: 'Two' }],
      volume: 'two',
    });
    expect(set.collection).toEqual({ name: 'Series', catalogue: [{ id: 'one', title: 'One' }, { id: 'two', title: 'Two' }], volume: 'two' });
    expect((await call('sandbox_list_assets', { kind: 'cover' })).collection.volume).toBe('two');
    expect((await call('sandbox_edit_cover', { action: 'set_collection', volume: 'three' })).error).toMatch(/No title "three".*one, two/);
    expect((await call('sandbox_edit_cover', { action: 'set_collection', catalogue: [{ id: 'a', title: 'A', resource: 'missing' }] })).error).toMatch(/No resource "missing"/);
    expect((await call('sandbox_edit_cover', { action: 'set_collection', catalogue: [{ id: 'a b', title: 'A' }] })).error).toMatch(/letters, digits/);
    // A catalogue without the volume's title drops the volume.
    await call('sandbox_edit_cover', { action: 'set_collection', catalogue: [{ id: 'one', title: 'One' }] });
    expect(get().config.production!.collection).toEqual({ name: 'Series', catalogue: [{ id: 'one', title: 'One' }] });
  });

  // #1679: text boxes anchored, continued, grown and shrunk.
  it('add text boxes anchored to a panel and to each other, continued, and report them', async () => {
    const { call, get } = harness({ ...book(), config: withVersion as never });
    const title = await call('sandbox_edit_cover', { action: 'text_box', name: 'title', rect: { x: 0, y: 0, width: 80, height: 20 }, anchor: { to: 'front', edge: 'top', y: 10 }, maxHeight: 40 });
    expect(title.error).toBeUndefined();
    expect(title.box).toMatchObject({ name: 'title', anchor: { to: 'front', edge: 'top', y: 10 }, maxHeight: 40 });
    await call('sandbox_edit_cover', { action: 'text_box', name: 'more', rect: { x: 0, y: 0, width: 80, height: 30 } });
    const blurb = await call('sandbox_edit_cover', { action: 'text_box', name: 'blurb', rect: { x: 0, y: 0, width: 80, height: 30 }, anchor: { to: 'title', edge: 'below', y: 4 }, next: 'more', fit: { minScale: 0.8 } });
    expect(blurb.rectMm.y).toBeCloseTo(title.rectMm.y + 20 + 4, 1);
    expect(blurb.issues).toEqual([]);
    const got = await call('sandbox_list_assets', { kind: 'cover' });
    expect(got.items).toEqual(expect.arrayContaining([expect.objectContaining({ id: 'blurb', anchor: { to: 'title', edge: 'below', y: 4 }, next: 'more', fit: { minScale: 0.8 } })]));
    expect(got.slots).toEqual(expect.arrayContaining([{ slot: 'more', text: null, continues: 'blurb' }]));
    expect((await call('sandbox_edit_cover', { action: 'text_box', name: 'x', rect: { x: 0, y: 0, width: 1, height: 1 }, anchor: { to: 'front', edge: 'below' } })).error).toMatch(/beside another text box/);
    expect((await call('sandbox_edit_cover', { action: 'text_box', name: 'blurb', next: 'nowhere' })).error).toMatch(/no other text box/);
    // Removing the box hung from lets the other go.
    const removed = await call('sandbox_edit_cover', { action: 'text_box', name: 'title', remove: true });
    expect(removed.removed).toBe('title');
    expect(get().config.cover!.textBoxes!.find((t) => t.name === 'blurb')!.anchor).toBeUndefined();
  });

  it('includes retail listing readout in sandbox_list_assets(kind="cover") when the binding profile has listing rules', async () => {
    const chapters = [chapter('a', 'Opening', '---\ntitle: The Book\nauthor: Someone\nkeywords:\n  - historical fiction\n  - mystery\ndescription: A gripping novel about printmaking.\n---\n\n# Opening\n\nSome words.\n')];
    const { call } = harness({
      chapters,
      markdown: chapters[0]!.markdown,
      config: { production: { versions: [{ id: 'kdp', name: 'KDP Paperback', binding: 'kdp-paperback-white' }] } } as never,
    });
    const got = await call('sandbox_list_assets', { kind: 'cover' });
    expect(got.listing).toMatchObject({
      platform: 'KDP',
      maxKeywords: 7,
    });
    expect(got.listing.keywords).toHaveLength(2);
    expect(got.listing.description.text).toContain('gripping novel');

    // Generic profile without listing rules omits listing
    const generic = harness({ ...book(), config: withVersion as never });
    expect('listing' in (await generic.call('sandbox_list_assets', { kind: 'cover' }))).toBe(false);
  });

  it('exposes expanded zones, image formats, and proof dpi on sandbox_export cover schema', async () => {
    const { tools, call } = harness({ ...book(), config: withVersion as never });
    const schema = tools.get('sandbox_export')!.inputSchema;
    expect(schema.properties!.format!.enum).toContain('cover');
    expect(schema.properties!.cover).toMatchObject({ type: 'object' });
    expect(schema.properties!.cover!.description).toContain('proof');
    expect(schema.properties!.cover!.description).toContain('zone');
    expect(schema.properties!.cover!.description).toContain('dpi');
    expect((await call('sandbox_export', { format: 'cover', cover: { output: 'gif' } })).error).toMatch(/format/);
    expect((await call('sandbox_export', { format: 'cover', cover: { output: 'png', zone: 'nope' } })).error).toMatch(/zone/);
    expect((await call('sandbox_export', { format: 'cover', cover: { output: 'proof', dpi: 1.5 } })).error).toMatch(/dpi/);
  });

  it('writes a print sheet from its source without requesting a canvas preview', async () => {
    const { call, host } = harness({ ...book(), config: withVersion as never });
    const preview = vi.spyOn(host.layout, 'build');
    const bytes = new TextEncoder().encode('%PDF-1.7\\nCover of The Book\\n%%EOF');
    const print = vi.fn(async () => ({
      bytes, pages: 1, diagnostics: [], exportDiagnostics: [],
      document: { pages: [{}], config: { page: { cutLines: { enabled: false } } } } as VDTDocument,
    }));
    host.layout.printPdf = print;
    const out = await call('sandbox_export', { format: 'cover', cover: { output: 'pdf' }, deliver: 'data' });
    expect(out).toMatchObject({ version: 'pb', sheet: 'cover', file: 'pb-cover.pdf', mimeType: 'application/pdf' });
    expect(atob(out.base64)).toContain('Cover of The Book');
    expect(print).toHaveBeenCalledWith(
      expect.objectContaining({ source: { content: expect.objectContaining({ markdown: expect.stringContaining('The Book') }) } }),
      expect.anything(),
    );
    expect(preview).not.toHaveBeenCalled();
  });

  it('exports and imports custom cover binding and paper profiles', async () => {
    const customConfig = {
      production: {
        papers: [{ id: 'cream-90', name: 'Cream 90g', type: 'bookWove', grammage: 90 }],
        bindings: [{ id: 'my-pb', name: 'My Paperback', style: 'perfect', measures: { bleed: 3 } }],
        versions: [{ id: 'pb', name: 'Paperback', binding: 'my-pb' }],
      },
    };
    const source = harness({ ...book(), config: customConfig as never });
    const exported = await exportCoverProfiles(source.host, {});
    expect(exported).toMatchObject({
      file: 'profiles.postext-production.json',
      mimeType: 'application/json',
      bindings: ['my-pb'],
      papers: ['cream-90'],
    });
    if (!('profiles' in exported)) throw new Error('expected profiles payload');
    expect(exported.profiles.format).toBe('postext-production');

    // Import into another book via base64 file
    const dest = harness({ ...book(), config: withVersion as never });
    const imported = await importCoverProfiles(dest.host, {
      file: { base64: exported.base64, fileName: exported.file },
    });
    expect(imported).toMatchObject({
      importedBindings: ['my-pb'],
      importedPapers: ['cream-90'],
      bindingsCount: 1,
      papersCount: 1,
    });
    expect(dest.get().config.production?.bindings).toHaveLength(1);
    expect(dest.get().config.production?.papers).toHaveLength(1);

    // Import via inline object replaces matching ids
    const reimported = await importCoverProfiles(dest.host, { profiles: exported.profiles });
    expect(reimported.bindingsCount).toBe(1);
    expect(dest.get().config.production?.bindings).toHaveLength(1);

    // Errors on empty export / invalid import
    const empty = harness({ ...book(), config: withVersion as never });
    await expect(exportCoverProfiles(empty.host, {})).rejects.toThrow(/no custom binding or paper profiles/i);
    await expect(importCoverProfiles(empty.host, { profiles: { format: 'wrong' } })).rejects.toThrow(/No valid binding or paper profiles/);
  });
});
