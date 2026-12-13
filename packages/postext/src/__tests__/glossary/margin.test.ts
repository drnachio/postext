// Glossary definitions in the margin (#1989): `glossary.margin` sets an
// entry's definition beside the line of its first use.
import { describe, expect, it } from 'vitest';
import { buildDocument } from '../../index.js';
import { createMeasurementCache } from '../../measure/index.js';
import { resolveGlossaryConfig, stripGlossaryDefaults } from '../../defaults/structure/glossary.js';
import { applyGlossaryUses } from '../../glossary/uses.js';
import { MARGIN_NOTE_PREFIX } from '../../glossary/margin/place.js';
import type { PostextConfig, VDTBlock, VDTDocument, VDTLine } from '../../index.js';
import type { GlossaryMarginConfig } from '../../types/structure/glossary.js';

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

const TERMS = [
  ':::terms',
  'kerning:',
  '  term: kerning',
  '  description: The space between a pair of letters, adjusted.',
  'tracking:',
  '  term: tracking',
  '  description: Letter-spacing applied to a whole run.',
  'leading:',
  '  term: leading',
  '',
  ':::',
].join('\n');

const FILL = 'Words set in the column to fill a line or two of text before the next use comes along.';

const mm = (value: number) => ({ value, unit: 'mm' as const });

function config(margin?: GlossaryMarginConfig, extra: Partial<PostextConfig> = {}): PostextConfig {
  return {
    page: { margins: { top: mm(20), bottom: mm(20), left: mm(20), right: mm(50) } },
    ...(margin ? { glossary: { margin } } : {}),
    ...extra,
  } as PostextConfig;
}

const build = (md: string, cfg: PostextConfig): VDTDocument => buildDocument({ markdown: md }, cfg, createMeasurementCache());
const notes = (doc: VDTDocument): VDTBlock[] => doc.pages.flatMap((p) => p.marginNotes.filter((b) => b.id.startsWith(MARGIN_NOTE_PREFIX)));
const text = (b: VDTBlock): string => b.lines.map((l) => l.text).join(' ');

/** The line holding `word` in the text. */
function lineOf(doc: VDTDocument, word: string): VDTLine {
  for (const b of doc.blocks) for (const l of b.lines) if (l.text.includes(word)) return l;
  throw new Error(`no line holds ${word}`);
}

describe('glossary margin config', () => {
  it('resolves and strips its defaults', () => {
    expect(resolveGlossaryConfig({}).margin).toBeUndefined();
    expect(resolveGlossaryConfig({ margin: {} }).margin).toMatchObject({ enabled: false, use: 'first', side: 'outer', headword: true, maxLines: 8, fallback: 'footnote' });
    expect(stripGlossaryDefaults({ margin: { enabled: true, use: 'first', side: 'outer' } })).toEqual({ margin: { enabled: true } });
    expect(stripGlossaryDefaults({ margin: { use: 'first' } })).toBeUndefined();
  });
});

describe('glossary definitions in the margin', () => {
  it('sets the first use\'s definition beside its line, in the margin, and none for a later use', () => {
    const md = `${TERMS}\n\nThe :gls{kerning} of a face. ${FILL} ${FILL}\n\n${FILL} Later :gls{kerning} again.`;
    const doc = build(md, config({ enabled: true }));
    const list = notes(doc);
    expect(list).toHaveLength(1);
    const note = list[0]!;
    expect(text(note)).toContain('kerning');
    expect(text(note)).toContain('The space between');
    // The headword in bold.
    expect(note.lines[0]!.segments?.find((s) => s.text.includes('kerning'))?.bold).toBe(true);
    // Its first baseline level with the use's line, in the right margin.
    const use = lineOf(doc, 'of a face');
    expect(note.lines[0]!.baseline).toBeCloseTo(use.baseline, 3);
    const page = doc.pages[note.pageIndex]!;
    expect(note.bbox.x).toBeGreaterThanOrEqual(page.contentArea.x + page.contentArea.width);
    expect(note.bbox.x + note.bbox.width).toBeLessThanOrEqual(page.width);
  });

  it('sets every use with `use: every`, and none for an entry with nothing to define', () => {
    const md = `${TERMS}\n\nThe :gls{kerning} of a face and its :gls{leading}. ${FILL}\n\n${FILL} ${FILL} ${FILL} Later :gls{kerning} again.`;
    expect(notes(build(md, config({ enabled: true, use: 'every' })))).toHaveLength(2);
  });

  it('stacks two notes of close lines one under the other', () => {
    const md = `${TERMS}\n\nThe :gls{kerning} and the :gls{tracking} of a face.`;
    const [a, b] = notes(build(md, config({ enabled: true })));
    expect(a && b).toBeTruthy();
    expect(b!.bbox.y).toBeGreaterThanOrEqual(a!.bbox.y + a!.bbox.height);
    expect(b!.bbox.x).toBeCloseTo(a!.bbox.x, 3);
  });

  it('takes the left margin with `side: left`', () => {
    const cfg = config({ enabled: true, side: 'left' });
    (cfg.page!.margins as Record<string, unknown>).left = mm(50);
    const doc = build(`${TERMS}\n\nThe :gls{kerning} of a face.`, cfg);
    const [note] = notes(doc);
    expect(note).toBeDefined();
    expect(note!.bbox.x + note!.bbox.width).toBeLessThanOrEqual(doc.pages[0]!.contentArea.x);
  });

  it('falls back to a footnote, with a warning, when the margin is too narrow', () => {
    const cfg = config({ enabled: true });
    (cfg.page!.margins as Record<string, unknown>).right = mm(8);
    const doc = build(`${TERMS}\n\nThe :gls{kerning} of a face.`, cfg);
    expect(notes(doc)).toHaveLength(0);
    const warning = doc.contentWarnings?.find((w) => w.kind === 'glossaryMarginUnplaced');
    expect(warning).toMatchObject({ kind: 'glossaryMarginUnplaced', id: 'kerning', reason: 'narrow', handling: 'footnote', pageIndex: 0 });
    // The definition is a footnote of the use.
    const footnote = doc.blocks.find((b) => b.footnoteNote !== undefined);
    expect(footnote && text(footnote)).toContain('The space between');
  });

  it('leaves the note out with `fallback: none`, and warns', () => {
    const cfg = config({ enabled: true, fallback: 'none', maxLines: 1, width: mm(20) });
    const doc = build(`${TERMS}\n\nThe :gls{kerning} of a face.`, cfg);
    expect(notes(doc)).toHaveLength(0);
    expect(doc.blocks.some((b) => b.footnoteNote !== undefined)).toBe(false);
    expect(doc.contentWarnings?.find((w) => w.kind === 'glossaryMarginUnplaced')).toMatchObject({ reason: 'long', handling: 'dropped' });
  });

  it('keeps the notes on the page of their use: those past its foot are left out', () => {
    const uses = Array.from({ length: 60 }, () => ':gls{kerning}').join(' ');
    const doc = build(`${TERMS}\n\n${uses}`, config({ enabled: true, use: 'every', fallback: 'none' }));
    const placed = notes(doc);
    expect(placed.length).toBeGreaterThan(1);
    for (const note of placed) {
      const page = doc.pages[note.pageIndex]!;
      expect(note.bbox.y + note.bbox.height).toBeLessThanOrEqual(page.contentArea.y + page.contentArea.height + 0.5);
    }
    const full = (doc.contentWarnings ?? []).filter((w) => w.kind === 'glossaryMarginUnplaced' && w.reason === 'full');
    expect(full.length).toBeGreaterThan(0);
    expect(placed.length + full.length).toBe(60);
  });

  it('keeps the notes clear of header and footer elements that reach into the margin (#2030)', () => {
    // A box hangs from the top of the page into the outer margin, below the
    // top of the text block; a folio stands in the margin above its foot.
    const header = { elements: [{ kind: 'box', id: 'tab', style: { backgroundColor: { hex: '#cccccc', model: 'hex' } }, placement: { anchor: { to: 'page', edge: 'top-right' }, size: { width: mm(45), height: mm(40) } } }] };
    const footer = { elements: [{ kind: 'text', id: 'folio', content: '{pageNumber}', fontSize: { value: 30, unit: 'pt' }, align: 'right', placement: { anchor: { to: 'page', edge: 'bottom-right' }, offset: { x: mm(-8), y: mm(-24) }, size: { width: mm(30), height: mm(14) } } }] };
    const fill = Array.from({ length: 80 }, () => FILL).join(' ');
    const doc = build(`${TERMS}\n\nThe :gls{kerning} of a face. ${fill} The :gls{tracking} of a run.`, config({ enabled: true, use: 'every', fallback: 'none' }, { header, footer } as Partial<PostextConfig>));
    const page = doc.pages[0]!;
    const furniture = [...(page.header?.blocks ?? []), ...(page.footer?.blocks ?? [])].map((b) => b.bbox);
    expect(furniture.length).toBe(2);
    const placed = notes(doc).filter((n) => n.pageIndex === 0);
    expect(placed.length).toBeGreaterThan(0);
    for (const note of placed) {
      for (const f of furniture) {
        const meets = note.bbox.x < f.x + f.width && f.x < note.bbox.x + note.bbox.width && note.bbox.y < f.y + f.height && f.y < note.bbox.y + note.bbox.height;
        expect(meets, `${note.id} meets ${JSON.stringify(f)}`).toBe(false);
      }
      expect(note.bbox.y).toBeGreaterThanOrEqual(page.contentArea.y - 0.5);
      expect(note.bbox.y + note.bbox.height).toBeLessThanOrEqual(page.contentArea.y + page.contentArea.height + 0.5);
    }
  });

  it('sets the notes in a side column kept for floats', () => {
    const doc = build(`${TERMS}\n\nThe :gls{kerning} of a face.`, config({ enabled: true }, { layout: { layoutType: 'oneAndHalf', sideColumnRole: 'floats' } } as Partial<PostextConfig>));
    const [note] = notes(doc);
    const side = doc.pages[0]!.columns.find((c) => c.kind === 'side')!;
    expect(note!.bbox.x).toBeCloseTo(side.bbox.x, 3);
    expect(note!.bbox.width).toBeCloseTo(side.bbox.width, 3);
  });

  it('leaves a book without the option as it was', () => {
    const md = `${TERMS}\n\nThe :gls{kerning} of a face. ${FILL}`;
    const strip = (doc: VDTDocument) => JSON.stringify(doc.pages.map((p) => ({ cols: p.columns.map((c) => c.blocks.map((b) => [b.bbox, b.lines.map((l) => [l.text, l.baseline])])), notes: p.marginNotes.length })));
    const plain = build(md, config());
    expect(strip(build(md, config({ enabled: false })))).toBe(strip(plain));
    expect(notes(plain)).toHaveLength(0);
  });

  it('writes a fallen-back use as a footnote call and its note in the uses pass', () => {
    const md = `${TERMS}\n\nThe :gls{kerning} and :gls{kerning}.`;
    const out = applyGlossaryUses(md, { config: resolveGlossaryConfig({}), carry: { marginFootnotes: ['kerning#2'] } })!.text;
    expect(out).toContain('[^gls-margin-kerning-2]');
    expect(out.match(/\[\^gls-margin-kerning-2\]/g)).toHaveLength(2);
    expect(out).toContain('[^gls-margin-kerning-2]: **kerning** The space between');
  });
});
