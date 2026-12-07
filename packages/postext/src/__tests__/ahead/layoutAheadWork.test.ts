import { afterEach, describe, expect, it } from 'vitest';
import { createLayoutAhead } from '../../ahead/index.js';
import { buildDocument } from '../../pipeline/build.js';
import { withLooseParagraphs, withLooseProbe } from '../../pipeline/build/passHelpers.js';
import { createMeasurementCache } from '../../measure/index.js';
import type { PerfStage } from '../../util/perfTap.js';
import type { PostextConfig } from '../../types.js';
import type { VDTBlock, VDTDocument } from '../../vdt.js';

// #1842: a letter laid out ahead in running text costs one layout of its
// paragraph. 1.112.0 laid the paragraph out three times on every key of a
// chapter where any lever had been used (once as it is, and once with each
// line a lever might ask of it, before and after the key), and measured
// its optimum again on each, though the cache held it.

class StubCtx {
  font = '';
  measureText(s: string): { width: number } {
    return { width: s.length * 7 };
  }
}
(globalThis as unknown as { OffscreenCanvas: unknown }).OffscreenCanvas = class {
  getContext(): StubCtx {
    return new StubCtx();
  }
};

const SENTENCE = 'La composición tipográfica editorial exige columnas alineadas, rejilla base estable y márgenes consistentes en cada página del documento. ';
const paragraph = (sentences: number): string => SENTENCE.repeat(sentences).trim();
const config = { headings: { balancing: { stretchAfterLists: false } } } as PostextConfig;
const MARKDOWN = Array.from({ length: 30 }, (_, i) => paragraph(i % 5 === 0 ? 7 : 2)).join('\n\n');
const build = (markdown: string): VDTDocument => buildDocument({ markdown }, config, createMeasurementCache());

type Tapped = { __postextPerfTap?: (stage: PerfStage, ms: number) => void };
afterEach(() => {
  delete (globalThis as Tapped).__postextPerfTap;
});

/** The builds and the line breakings `keys` letters typed into `block`
 *  cost, past the first key (which lays out the text before it too). */
function work(doc: VDTDocument, block: VDTBlock, keys = 6): { builds: number; breaks: number } {
  const ahead = createLayoutAhead({ config });
  let markdown = MARKDOWN;
  let at = block.sourceStart! + 9;
  const counts = { builds: 0, breaks: 0 };
  for (let key = 0; key < keys; key++) {
    (globalThis as Tapped).__postextPerfTap = key === 0 ? undefined : (stage) => {
      if (stage === 'build.rounds') counts.builds++;
      else if (stage === 'kp') counts.breaks++;
    };
    const result = ahead.edit(doc, markdown, { start: at, end: at, text: 'i' });
    expect(result.refused, `key ${key}`).toBeUndefined();
    markdown = result.markdown!;
    doc = result.document!;
    at++;
  }
  delete (globalThis as Tapped).__postextPerfTap;
  return { builds: counts.builds / (keys - 1), breaks: counts.breaks / (keys - 1) };
}

describe('the work a letter laid out ahead costs (#1842)', () => {
  const doc = build(MARKDOWN);
  // A paragraph whole in the first column of the second page, after
  // another, with no lever on it.
  const whole = (b: VDTBlock): boolean => b.type === 'paragraph' && b.lines.length >= 2 && !b.balancing && !b.id.includes('-cont-') && !doc.blocks.some((o) => o.id.startsWith(`${b.id}-cont-`));
  const typed = doc.pages[1]!.columns[0]!.blocks.find((b, i) => i > 0 && whole(b))!;
  const before = doc.pages[1]!.columns[0]!.blocks[0]!;
  // The last page's columns are cut level; the first page's are apart.
  const beside = doc.pages[1]!.columns.at(-1)!.blocks.at(-1)!;
  const typedApart = doc.pages[0]!.columns[0]!.blocks.find((b, i) => i > 0 && whole(b))!;
  const besideApart = doc.pages[0]!.columns.at(-1)!.blocks.at(-1)!;
  /** `doc` with its levers taken away and `levers` set on `on`. */
  const withLevers = (on: VDTBlock | undefined, levers: string[]): VDTDocument => {
    const copy = JSON.parse(JSON.stringify(doc)) as VDTDocument;
    const byId = new Map(copy.blocks.map((b) => [b.id, b]));
    for (const b of copy.blocks) {
      delete b.balancing;
      if (on && b.id === on.id) b.balancing = { levers, extraLines: 0 } as unknown as VDTBlock['balancing'];
    }
    // The page's blocks are the document's: one object for each.
    for (const p of copy.pages) for (const c of p.columns) c.blocks = c.blocks.map((b) => byId.get(b.id) ?? b);
    return copy;
  };
  const key = (d: VDTDocument, on = typed): VDTBlock => d.blocks.find((b) => b.id === on.id)!;
  const plain = withLevers(undefined, []);
  const base = work(plain, key(plain));

  it('is one layout of the paragraph, where no lever asks a line of it', () => {
    expect(doc.pages.length).toBeGreaterThan(1);
    expect(typed).toBeDefined();
    expect(doc.pages[1]!.columns.every((c) => c.trailingCap)).toBe(true);
    expect(doc.pages[0]!.columns.some((c) => c.trailingCap || c.bandCapped)).toBe(false);
    expect(base.builds).toBe(1);
    expect(base.breaks).toBeGreaterThan(0);
  });

  it('stays one layout, with no more breaking, where a box was only moved down into its column\'s foot', () => {
    // A box closing a column of the page before, and one closing the
    // paragraph's own column: neither passes a line on.
    for (const on of [doc.pages[0]!.columns.at(-1)!.blocks.at(-1)!, before]) {
      const boxed = withLevers(on, ['trailingCallout']);
      expect(work(boxed, key(boxed)), on.id).toEqual(base);
    }
  });

  it('stays one layout, with no more breaking, where a lever was used in a later column the paragraph\'s shares nothing with', () => {
    const plainApart = work(plain, key(plain, typedApart));
    expect(plainApart.builds).toBe(1);
    const later = withLevers(besideApart, ['heading']);
    expect(work(later, key(later, typedApart))).toEqual(plainApart);
  });

  it('stays one layout where a lever may ask a line of the paragraph, and asks it in that layout', () => {
    // A heading set lower on the page before, in the paragraph's column, or
    // in a later column whose foot is cut level with the paragraph's: what
    // closed the gap may be a line the paragraph's column passed on.
    for (const asked of [withLevers(doc.pages[0]!.columns[0]!.blocks[0], ['heading']), withLevers(before, ['heading']), withLevers(beside, ['heading'])]) {
      const { builds, breaks } = work(asked, key(asked));
      expect(builds).toBe(1);
      expect(breaks).toBeGreaterThan(base.breaks);
    }
  });
});

describe('a paragraph asked in its own layout whether it would take a line (#1842)', () => {
  // As the slices laid out ahead are built: no column balancing of their own.
  const alone = { ...config, headings: { balancing: { ...config.headings?.balancing, enabled: false } } } as PostextConfig;
  const WORDS = 'tipografía columna rejilla margen página línea texto'.split(' ');

  it('answers as the build that sets the line on it', () => {
    const seen = new Set<string>();
    for (let extra = 0; extra < 40; extra++) {
      const text = `${paragraph(2)} ${Array.from({ length: extra }, (_, i) => WORDS[i % WORDS.length]).join(' ')}`.trim();
      const markdown = `# Título\n\n${text}\n`;
      const cache = createMeasurementCache();
      const at = markdown.indexOf(text);
      const set = buildDocument({ markdown }, alone, cache);
      const block = set.blocks.find((b) => b.sourceStart === at)!;
      for (const lines of [1, -1]) {
        const took = new Map<number, boolean>();
        const probed = withLooseProbe({ at, lines: [lines], took }, () => buildDocument({ markdown }, alone, cache));
        // The probe leaves the paragraph as it is.
        expect(JSON.stringify(probed.blocks)).toBe(JSON.stringify(set.blocks));
        const seeded = withLooseParagraphs({ balanceLooseness: new Map([[block.contentIndex!, lines]]) }, () => buildDocument({ markdown }, alone, createMeasurementCache()));
        const built = seeded.blocks.find((b) => b.sourceStart === at)?.balancing?.extraLines === lines;
        expect(took.get(lines), `${extra} words more, ${lines}`).toBe(built);
        seen.add(`${lines}:${built}`);
      }
    }
    // Both answers, for a line more and a line fewer.
    expect([...seen].sort()).toEqual(['-1:false', '-1:true', '1:false', '1:true']);
  });
});
