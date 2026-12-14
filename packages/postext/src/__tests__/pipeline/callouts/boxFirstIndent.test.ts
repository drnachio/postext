import { describe, it, expect } from 'vitest';
import { buildDocument } from '../../../pipeline/index.js';
import { createMeasurementCache } from '../../../measure/index.js';
import { collectContentWarnings } from '../../../pipeline/contentWarnings/sourceWarnings.js';
import { migrateConfig, pinLegacyBoxFirstIndent, CONFIG_VERSION } from '../../../bundle/configVersion.js';
import { resolveBodyTextConfig, stripBodyTextDefaults } from '../../../defaults/index.js';
import type { PostextConfig, VDTBlock, VDTDocument } from '../../../index.js';

// #2020: the first paragraph of a box is set flush, as after a heading,
// when the book sets its first paragraphs flush (`indentAfterHeading:
// false`) — up to 1.133 it took the indent unless a heading came right
// before the box. `bodyText.indentFirstInBox` sets it on its own.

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

const mm = (value: number) => ({ value, unit: 'mm' as const });
const INDENT_PX = (8 / 25.4) * 150;
const TEXT = 'Text in the box, long enough to run over several lines of the column of the page it is set on.';

const config = (body: PostextConfig['bodyText'] = {}): PostextConfig => ({
  page: { width: mm(160), height: mm(200), dpi: 150, margins: { top: mm(10), bottom: mm(10), left: mm(10), right: mm(10) } },
  layout: { layoutType: 'single' },
  header: { elements: [] },
  footer: { elements: [] },
  bodyText: { firstLineIndent: mm(8), indentAfterHeading: false, ...body },
  calloutStyles: [{ id: 'box' }, { id: 'aside' }],
});

function build(md: string, cfg: PostextConfig = config()): VDTDocument {
  return buildDocument({ markdown: md }, cfg, createMeasurementCache());
}

/** The first-line indent of each paragraph in the box that starts with `Text in`. */
function boxIndents(doc: VDTDocument): number[] {
  return doc.blocks.filter((b: VDTBlock) => b.type === 'paragraph' && b.lines[0]?.text.startsWith('Text in'))
    .map((p) => p.lines[0]!.bbox.x - p.bbox.x);
}

const BOX = `Body paragraph before the box.\n\n:::callout{type="box"}\n${TEXT}\n\n${TEXT}\n:::`;

describe('the first paragraph of a box (#2020)', () => {
  it('is flush after a paragraph, its second paragraph indented', () => {
    const [first, second] = boxIndents(build(BOX));
    expect(first).toBeCloseTo(0, 3);
    expect(second).toBeCloseTo(INDENT_PX, 1);
  });

  it('is flush inside a :::paragraphs group of the box, and in a nested box', () => {
    expect(boxIndents(build(`Body.\n\n:::callout{type="box"}\n:::paragraphs\n${TEXT}\n:::\n:::`))[0]).toBeCloseTo(0, 3);
    expect(boxIndents(build(`Body.\n\n:::callout{type="box"}\nOuter text that opens the box.\n\n:::callout{type="aside"}\n${TEXT}\n:::\n:::`))[0]).toBeCloseTo(0, 3);
  });

  it('a paragraph after an empty box is not the head of a box', () => {
    const doc = build(`Body.\n\n:::callout{type="box"}\n:::\n\n${TEXT}`);
    expect(boxIndents(doc)[0]).toBeCloseTo(INDENT_PX, 1);
  });

  it('indentFirstInBox: true indents it, unless a heading comes right before the box (1.133)', () => {
    expect(boxIndents(build(BOX, config({ indentFirstInBox: true })))[0]).toBeCloseTo(INDENT_PX, 1);
    expect(boxIndents(build(`# Title\n\n:::callout{type="box"}\n${TEXT}\n:::`, config({ indentFirstInBox: true })))[0]).toBeCloseTo(0, 3);
  });

  it('follows indentAfterHeading by default: a book that indents every paragraph indents it', () => {
    expect(boxIndents(build(BOX, config({ indentAfterHeading: true })))[0]).toBeCloseTo(INDENT_PX, 1);
    // …and sets it flush when asked.
    expect(boxIndents(build(BOX, config({ indentAfterHeading: true, indentFirstInBox: false })))[0]).toBeCloseTo(0, 3);
  });

  it('resolves to indentAfterHeading and strips as its default', () => {
    expect(resolveBodyTextConfig({ indentAfterHeading: false }).indentFirstInBox).toBe(false);
    expect(resolveBodyTextConfig({}).indentFirstInBox).toBe(true);
    expect(resolveBodyTextConfig({ indentAfterHeading: false, indentFirstInBox: true }).indentFirstInBox).toBe(true);
    expect(stripBodyTextDefaults({ indentAfterHeading: false, indentFirstInBox: false })).toEqual({ indentAfterHeading: false });
    expect(stripBodyTextDefaults({ indentAfterHeading: false, indentFirstInBox: true })).toEqual({ indentAfterHeading: false, indentFirstInBox: true });
  });
});

describe('pinLegacyBoxFirstIndent (#2020)', () => {
  it('pins a book stored under 26 that sets its first paragraphs flush and holds a box', () => {
    expect(CONFIG_VERSION).toBe(27);
    const cfg = config();
    const pinned = migrateConfig(cfg, 25, { content: BOX });
    expect(pinned.bodyText?.indentFirstInBox).toBe(true);
    expect(boxIndents(build(BOX, pinned))[0]).toBeCloseTo(INDENT_PX, 1);
    // No box in the text, a book that indents after headings, or today's: nothing.
    expect(migrateConfig(cfg, 25, { content: 'Text.' }).bodyText?.indentFirstInBox).toBeUndefined();
    const indents = config({ indentAfterHeading: true });
    expect(pinLegacyBoxFirstIndent(indents)).toBe(indents);
    expect(migrateConfig(cfg, CONFIG_VERSION, { content: BOX })).toBe(cfg);
  });
});

describe(':::callout{style} (#2020)', () => {
  const warnings = (md: string) => collectContentWarnings(md, config()).filter((w) => w.kind === 'unknownCalloutType');

  it('warns that a box names its style with type', () => {
    const [w] = warnings(':::callout{style="aside"}\nText.\n:::');
    expect(w).toMatchObject({ kind: 'unknownCalloutType', type: 'aside', attribute: 'style' });
    expect(warnings(':::callout{style="missing"}\nText.\n:::')).toHaveLength(1);
  });

  it('says nothing when style names the style the box takes, or type is given', () => {
    expect(warnings(':::callout{style="box"}\nText.\n:::')).toHaveLength(0);
    expect(warnings(':::callout{type="aside" style="x"}\nText.\n:::')).toHaveLength(0);
  });
});
