// A new width must not offer a new paragraph-wide tracking value
// after any line has been published (#2677).
import { beforeAll, describe, expect, it } from 'vitest';
// @ts-expect-error -- Node test fixture, compiled without @types/node.
import { readFileSync as read } from 'node:fs';
import { buildDocument, type PostextConfig } from '../../../index.js';
import { measureWithFontFiles, noteMeasuredFace } from '../../../shaping/index.js';

const pt = (value: number) => ({ value, unit: 'pt' as const });
const config = (share: number): PostextConfig => ({
  locale: 'en',
  page: { dpi: 72, width: pt(540), height: pt(162), margins: { top: pt(20), bottom: pt(20), left: pt(20), right: pt(20) } },
  header: { elements: [] }, footer: { elements: [] },
  headings: { fontFamily: 'Open Sans', balancing: { enabled: false } },
  layout: { layoutType: 'oneAndHalf', sideColumnRole: 'text', sideColumnPercent: share, gutterWidth: pt(12) },
  bodyText: { fontFamily: 'Open Sans', fontSize: pt(10), lineHeight: pt(13), textAlign: 'left', firstLineIndent: pt(0),
    hyphenation: { enabled: false }, paragraphSpacing: false },
});

beforeAll(async () => {
  await measureWithFontFiles();
  const file = read as (url: URL) => Uint8Array;
  for (const style of ['normal', 'italic'] as const) {
    const name = style === 'normal' ? 'OpenSans-400.ttf' : 'OpenSans-400i.ttf';
    const bytes = file(new URL(`../../../../../postext-cli/fonts/${name}`, import.meta.url));
    expect(noteMeasuredFace('Open Sans', 400, style, new Uint8Array(bytes))).toBe(true);
  }
});

describe('retaining tracking at a column turn', () => {
  const unit = 'The last light shone across the bay. ';
  it('keeps the first nine lines and fits the rest of the paragraph in the narrow side column', () => {
    const markdown = unit.repeat(6) + 'New context. ' + unit.repeat(26).trimEnd();
    const doc = buildDocument({ markdown }, config(18));
    const [main, side] = doc.pages[0]!.columns;
    const prefix = main!.blocks[0]!.lines;
    expect(prefix).toHaveLength(9);
    expect(prefix.at(-1)!.sourceEnd).toBe(780);
    expect(side!.blocks[0]!.lines[0]!.sourceStart).toBe(781);
    for (const line of side!.blocks[0]!.lines) {
      expect(line.bbox.x + line.bbox.width).toBeLessThanOrEqual(520.5);
    }
    expect(doc.pages).toHaveLength(2);
    const lines = doc.pages.flatMap(p => p.columns.flatMap(c => c.blocks.flatMap(b => b.lines)));
    expect(lines.map(l => l.text).join(' ')).toBe(markdown);
    for (const line of lines) expect(markdown.slice(line.sourceStart, line.sourceEnd)).toBe(line.text);
  });

  it('retains the tracking that shortened the initial paragraph when it moves into a wider slot', () => {
    const text = '*The last light* shone across the bay. '.repeat(29).trimEnd();
    const markdown = text.replace('bay.', 'new bay.');
    const doc = buildDocument({ markdown }, config(62));
    const blocks = doc.pages.flatMap(p => p.columns.flatMap(c => c.blocks));
    expect(blocks[0]!.runtFix?.tracking).toBe(10);
    for (const b of blocks) expect(b.letterSpacing).toBe(-0.1);
    expect(blocks[1]!.lines.some(l => l.bbox.width > 220)).toBe(true);
    expect(blocks.flatMap(b => b.lines.map(l => l.text)).join(' ')).toBe(markdown.replaceAll('*', ''));
  });
});
