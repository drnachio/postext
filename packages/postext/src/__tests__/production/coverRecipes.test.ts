import { describe, expect, it } from 'vitest';
// @ts-expect-error -- a Node built-in: the package compiles without @types/node.
import { readFileSync as readFile } from 'node:fs';
import { buildCover, coverGuideShapes, lintListing, listingRulesOf, type BuildCoverInput, type BuiltCover } from '../../production/index.js';

// Nothing changes for a host that does not ask (#1799): the Cookbook's
// cover recipes (Nº 200, 225 and 226) give the sheets, the guides and the
// issues they gave before the spine's source, the bleed guide and the
// IngramSpark and Lulu listing rules were here.
//
// `coverRecipes.fixture.json` holds, for each version of each recipe, what
// its pen passes to `buildCover` (its production, cover and page blocks,
// the cover's Markdown and the sample's front matter) and what the engine
// answered at 3cc4f7a73, the commit before #1799. It is not to be written
// again from a later engine: a difference here is a change to a cover
// nobody asked for.

(globalThis as unknown as { OffscreenCanvas: unknown }).OffscreenCanvas = class {
  getContext() {
    return { font: '', measureText: (t: string) => ({ width: t.length * 7 }) };
  }
};

interface Case {
  recipe: string;
  number: number;
  input: BuildCoverInput;
  expected: { spine: unknown; measures: unknown; sheet: unknown; barcodeBox: unknown; guides: unknown; issues: { kind: string }[]; page: string };
}
const cases = JSON.parse((readFile as (path: URL, encoding: 'utf8') => string)(new URL('./coverRecipes.fixture.json', import.meta.url), 'utf8')) as Case[];
const json = <T>(value: T): T => JSON.parse(JSON.stringify(value)) as T;
/** FNV-1a over the JSON of a value, with its length: enough to tell two
 *  cover pages apart. */
const sha = (value: unknown) => {
  const text = JSON.stringify(value);
  let h = 0x811c9dc5;
  for (let i = 0; i < text.length; i++) h = Math.imul(h ^ text.charCodeAt(i), 0x01000193) >>> 0;
  return `${text.length}:${h.toString(16)}`;
};
const built = (c: Case) => buildCover(c.input) as BuiltCover;

describe('the Cookbook\'s cover recipes, as before #1799', () => {
  it('covers Nº 200, Nº 225 and the three printers of Nº 226', () => {
    expect(cases.map((c) => `${c.number} ${String(c.input.version)}`)).toEqual(['200 paperback', '225 kdp', '226 kdp', '226 ingram', '226 lulu']);
  });

  for (const c of cases) {
    const name = `Nº ${c.number} ${String(c.input.version)}`;

    it(`${name}: the same sheet, spine and measures`, () => {
      const cover = built(c);
      const { source, ...spine } = cover.sheets.spine;
      expect(json(spine)).toEqual(c.expected.spine);
      expect(json(cover.sheets.measures)).toEqual(c.expected.measures);
      expect(json(cover.sheet)).toEqual(c.expected.sheet);
      expect(json(cover.barcodeBox ?? null)).toEqual(c.expected.barcodeBox);
      // The one thing added to the reading says where the spine is from.
      expect(source).toBe({ paperback: 'paper', kdp: 'pageCaliper', ingram: 'estimate', lulu: 'spineTable' }[String(c.input.version)]);
    });

    it(`${name}: the same guides, none of them the bleed`, () => {
      const guides = json(coverGuideShapes(built(c)));
      expect(guides).toEqual(c.expected.guides);
      expect(guides.some((g) => g.family === 'bleed')).toBe(false);
    });

    it(`${name}: the same issues and the same cover page`, () => {
      const cover = built(c);
      expect(json(cover.issues)).toEqual(c.expected.issues);
      expect(sha({ template: cover.config.pageTemplates!.at(-1), page: cover.config.page, markdown: cover.content.markdown })).toBe(c.expected.page);
    });
  }

  it('Nº 226: Lulu\'s rules would report the description\'s tags, so its profile does not carry them', () => {
    const lulu = cases.find((c) => c.number === 226 && c.input.version === 'lulu')!;
    const cover = built(lulu);
    expect(cover.sheets.profile.listing).toBeUndefined();
    expect(cover.issues.some((i) => i.kind.startsWith('listing'))).toBe(false);
    // A host that asks for the platform's rules gets them read.
    const asked = lintListing(lulu.input.metadata, listingRulesOf(cover.sheets.profile)!);
    expect(asked.map((i) => i.kind)).toContain('listingDescriptionTag');
  });
});
