import { describe, expect, it } from 'vitest';
import type { CalloutStyleConfig, PostextConfig } from '../../types.js';
import { arabicDefaults, chineseDefaults, frameStyleLibrary, japaneseDefaults, mergeFrameStyles, undoDefaults } from '../../review/index.js';

// postext/review (#1757): what a host other than the Sandbox offers a
// person to accept, from a configuration alone, with no Sandbox state.

describe('language defaults as pure functions of a configuration', () => {
  it('chineseDefaults gives the rows and the configuration they make, and leaves the input alone', () => {
    const before: PostextConfig = {};
    const r = chineseDefaults(before, { locale: 'zh-Hans', vertical: false });
    expect(r.locale).toBe('zh-Hans');
    expect(r.changes.length).toBeGreaterThan(0);
    expect(r.changes.some((c) => c.required)).toBe(true);
    for (const c of r.changes) expect(typeof c.id).toBe('string');
    expect(r.config.locale).toBe('zh-Hans');
    expect(before).toEqual({});
    // Applying the result again changes nothing more.
    expect(chineseDefaults(r.config, { locale: 'zh-Hans', vertical: false }).changes.filter((c) => !c.applied)).toEqual([]);
  });

  it('an optional row left out of `include` is not applied', () => {
    const all = chineseDefaults({}, { locale: 'zh-Hant', vertical: true });
    const optional = all.changes.find((c) => !c.required && !c.customised);
    expect(optional).toBeDefined();
    const some = chineseDefaults({}, { locale: 'zh-Hant', vertical: true, include: [] });
    expect(some.changes.find((c) => c.id === optional!.id)?.applied).toBe(false);
  });

  it('japaneseDefaults takes the font subsets as an option instead of fetching them', () => {
    const r = japaneseDefaults({}, { book: 'vertical', fontSubsets: () => ['latin', 'japanese'] });
    expect(r.config.locale).toMatch(/^ja/);
    expect(r.changes.length).toBeGreaterThan(0);
      });

  it('arabicDefaults sets the book in Arabic faces and undoDefaults takes it back', () => {
    const r = arabicDefaults({}, { locale: 'ar' });
    expect(r.changes.map((c) => c.id)).toContain('bodyFont');
    expect(r.config.bodyText?.fontFamily).toBe('Amiri');
    const undone = undoDefaults(r.config, {}, r.config);
    expect(undone.config).toEqual({});
  });
});

const box = (id: string, padding: number): CalloutStyleConfig => ({
  id,
  background: { hex: '#fde9d9', model: 'hex' },
  padding: { top: { value: padding, unit: 'mm' }, right: { value: padding, unit: 'mm' }, bottom: { value: padding, unit: 'mm' }, left: { value: padding, unit: 'mm' } },
});

describe('merging box styles in one call', () => {
  const config: PostextConfig = {
    calloutStyles: [box('box-a', 4), box('box-b', 4.2), { id: 'warning', background: { hex: '#ff0000', model: 'hex' }, border: { enabled: true }, stripe: { enabled: true }, icon: { kind: 'glyph', glyph: '!' } }],
    pageTemplates: [{ id: 't', frames: [{ name: 'side', style: 'box-b' }] }],
  };
  const chapters = [
    { id: 'c1', markdown: ':::callout{type="box-a"}\nOne.\n:::\n\n:::callout{type="box-b"}\nTwo.\n:::\n' },
    { id: 'c2', markdown: ':::callout{type="warning"}\nThree.\n:::\n' },
  ];

  it('the library suggests the styles that look alike', () => {
    const lib = frameStyleLibrary(config, chapters);
    expect(lib.suggestions.map((s) => [s.keep, ...s.merge].sort())).toContainEqual(['box-a', 'box-b']);
  });

  it('gives the configuration and each rewritten chapter', () => {
    const r = mergeFrameStyles(config, chapters, [{ keep: 'box-a', merge: ['box-b'] }]);
    expect(r.merged).toEqual(['box-b']);
    expect(r.config.calloutStyles!.map((s) => s.id)).toEqual(['box-a', 'warning']);
    expect(r.config.pageTemplates![0]!.frames![0]!.style).toBe('box-a');
    expect(r.chapters).toEqual([{ id: 'c1', markdown: ':::callout{type="box-a"}\nOne.\n:::\n\n:::callout{type="box-a"}\nTwo.\n:::\n' }]);
    expect(r.fenceCount).toBe(1);
    expect(config.calloutStyles!.length).toBe(3);
  });

  it('refuses a style the book has not, and leaves a book with no styles of its own as it is', () => {
    expect(() => mergeFrameStyles(config, chapters, [{ keep: 'box-a', merge: ['nope'] }])).toThrow(/nope/);
    const plain: PostextConfig = {};
    expect(mergeFrameStyles(plain, chapters, [{ keep: 'a', merge: ['b'] }]).config).toBe(plain);
  });
});
