import { describe, it, expect } from 'vitest';
import { buildDocument } from '../../pipeline/build.js';
import { createMeasurementCache } from '../../measure/index.js';
import { renderToHtml } from '../../html-backend/html-backend.js';
import { exerciseAnswerKey, type ExerciseData } from '../../exercises/digital.js';
import { formatWarning } from '../../pipeline/contentWarnings/formatWarning.js';
import type { PostextConfig } from '../../types.js';
import type { VDTDocument } from '../../vdt.js';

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

const templateConfig: PostextConfig = {
  headings: { balancing: { enabled: false } },
  page: { width: mm(148), height: mm(210), margins: { top: mm(15), bottom: mm(15), left: mm(15), right: mm(15) } },
  layout: { layoutType: 'single' },
  pageTemplates: [
    {
      id: 'worksheet',
      name: 'Worksheet',
      area: 'trim',
      frames: [
        { name: 'body', placement: { anchor: { to: 'page', edge: 'top-left' }, offset: { x: mm(15), y: mm(15) } }, width: mm(118), height: mm(50) },
        { name: 'blank1', placement: { anchor: { to: 'page', edge: 'top-left' }, offset: { x: mm(20), y: mm(80) } }, width: mm(40), height: mm(10), optional: true },
        { name: 'lines', placement: { anchor: { to: 'page', edge: 'top-left' }, offset: { x: mm(20), y: mm(110) } }, width: mm(100), height: mm(30), optional: true },
        { name: 'bar', placement: { anchor: { to: 'page', edge: 'top-left' }, offset: { x: mm(20), y: mm(150) } }, width: mm(100), height: mm(10), optional: true },
      ],
    },
  ],
};

const build = (md: string, cfg: PostextConfig = templateConfig): VDTDocument =>
  buildDocument({ markdown: md }, cfg, createMeasurementCache());

const dataOf = (html: string): ExerciseData => {
  const marker = '<script type="application/json" class="pt-exercises">';
  const start = html.indexOf(marker);
  expect(start).toBeGreaterThanOrEqual(0);
  const end = html.indexOf('</script>', start);
  return JSON.parse(html.slice(start + marker.length, end)) as ExerciseData;
};

describe('overlay exercises on composed pages (#2291)', () => {
  const basePage = [
    '::::page{template="worksheet" id="p1"}',
    ':::frame{slot="body"}',
    'Complete the worksheet below without disturbing the printed design.',
    ':::',
    '::::',
  ].join('\n');

  const withOverlay = [
    '::::page{template="worksheet" id="p1"}',
    ':::frame{slot="body"}',
    'Complete the worksheet below without disturbing the printed design.',
    ':::',
    '',
    ':::exercise{#act-1 overlay type="gaps" bar="#bar"}',
    '- g1: [[water | Water]] {at="#blank1"}',
    '- g2: [[oxygen]] {rect="70mm 80mm 40mm 10mm"}',
    ':::hint',
    'Think of H2O and O2.',
    ':::',
    ':::',
    '',
    ':::exercise{#act-2 overlay type="choice"}',
    '- [ ] Option A {rect="20mm 96mm 8mm 8mm"}',
    '- [x] Option B {rect="36mm 96mm 8mm 8mm"}',
    ':::',
    '',
    ':::exercise{#act-3 overlay type="open"}',
    '- t1 {at="#lines" lines="3"}',
    ':::solution',
    'Plants convert sunlight into chemical energy.',
    ':::',
    ':::',
    '::::',
  ].join('\n');

  it('produces identical print layout with and without overlay exercises', () => {
    const plain = build(basePage);
    const overlaid = build(withOverlay);

    expect(overlaid.pages).toHaveLength(plain.pages.length);
    // Print blocks, floats, lines and composed frames are byte-identical.
    expect(overlaid.blocks.map((b) => ({ type: b.type, text: b.lines.map((l) => l.text), bbox: b.bbox })))
      .toEqual(plain.blocks.map((b) => ({ type: b.type, text: b.lines.map((l) => l.text), bbox: b.bbox })));
    expect(overlaid.pages[0]!.composed!.frames.map((f) => ({ name: f.name, rect: f.rect })))
      .toEqual(plain.pages[0]!.composed!.frames.map((f) => ({ name: f.name, rect: f.rect })));
    // No synthetic exercise box styles leaked into print config.
    expect(overlaid.config.calloutStyles).toEqual(plain.config.calloutStyles);
  });

  it('resolves frame-bound and coordinate regions and renders interactive overlay HTML', () => {
    const doc = build(withOverlay);
    expect(doc.exercises).toHaveLength(3);
    expect(doc.exerciseDigital).toBeDefined();

    const [gaps, choice, open] = doc.exercises!;
    expect(gaps!.anchor).toBe('act-1');
    expect(gaps!.overlay?.pageIndex).toBe(0);
    expect(gaps!.slots).toHaveLength(2);
    expect(gaps!.slots[0]!.key).toBe('g1');
    expect(gaps!.slots[0]!.accept).toEqual(['water', 'Water']);
    // Frame-bound blank1 at x=20mm, y=80mm, w=40mm, h=10mm.
    const pxPerMm = doc.config.page.dpi / 25.4;
    expect(gaps!.slots[0]!.region!.x).toBeCloseTo(20 * pxPerMm, 1);
    expect(gaps!.slots[0]!.region!.y).toBeCloseTo(80 * pxPerMm, 1);
    expect(gaps!.slots[0]!.region!.width).toBeCloseTo(40 * pxPerMm, 1);
    expect(gaps!.slots[0]!.region!.height).toBeCloseTo(10 * pxPerMm, 1);
    // Coordinate-bound g2 at x=70mm, y=80mm, w=40mm, h=10mm.
    expect(gaps!.slots[1]!.region!.x).toBeCloseTo(70 * pxPerMm, 1);
    // Explicit bar="#bar" sets outer box to bar frame at y=150mm.
    expect(gaps!.overlay!.bbox.y).toBeCloseTo(150 * pxPerMm, 1);

    // Choice slot has per-option regions q1o1, q1o2.
    expect(choice!.slots[0]!.correct).toEqual([2]);
    expect(Object.keys(choice!.slots[0]!.regions!)).toEqual(['q1o1', 'q1o2']);

    // Open slot inherits box id and 3-line spacing.
    expect(open!.slots[0]!.kind).toBe('text');
    expect(open!.slots[0]!.box).toBeDefined();
    expect(open!.slots[0]!.linePt).toBeCloseTo(((30 * pxPerMm / 3) * 72) / doc.config.page.dpi, 1);

    // HTML output contains overlay layer, boxes, slots and JSON data.
    const html = renderToHtml(doc);
    expect(html).toContain('class="pt-ex-overlay"');
    expect(html).toContain(`data-pt-exercise="${gaps!.id}"`);
    expect(html).toContain('data-pt-slot="g1"');
    expect(html).toContain('data-pt-slot="g2"');
    expect(html).toContain('data-pt-slot="q1o1"');
    expect(html).toContain('data-pt-slot="q1o2"');
    expect(html).toContain(`data-pt-box="${open!.slots[0]!.box}"`);
    const data = dataOf(html);
    expect(data.exercises).toHaveLength(3);
  });

  it('combines cleanly with exercises.digital.keys: "omit" (#2292)', () => {
    const doc = build(withOverlay, { ...templateConfig, exercises: { digital: { keys: 'omit' } } });
    const html = renderToHtml(doc);
    const data = dataOf(html);
    expect(data.keys).toBe('omit');
    expect(html).not.toContain('oxygen');
    expect(html).not.toContain('chemical energy');
    expect(html).toContain('class="pt-ex-overlay"');
    expect(data.exercises[0]!.overlay?.pageIndex).toBe(0);
    expect(data.exercises[0]!.slots[0]!.region).toBeDefined();
    const key = exerciseAnswerKey(doc);
    expect(key.exercises[0]!.slots[1]!.accept).toEqual(['oxygen']);
  });

  it('emits structured warnings for misplaced, unknown-frame, missing, out-of-bounds and overlapping regions', () => {
    const badMd = [
      ':::exercise{#outside overlay}',
      '- g1: [[x]] {rect="10mm 10mm 20mm 8mm"}',
      ':::',
      '',
      '::::page{template="worksheet"}',
      ':::frame{slot="body"}',
      'Body text.',
      ':::',
      ':::exercise{#bad overlay type="gaps"}',
      '- g1: [[a]] {at="#missing-frame"}',
      '- g2: [[b]]',
      '- g3: [[c]] {rect="140mm 20mm 20mm 10mm"}',
      '- g4: [[d]] {rect="20mm 80mm 30mm 10mm"}',
      '- g5: [[e]] {rect="30mm 80mm 30mm 10mm"}',
      ':::',
      '::::',
    ].join('\n');
    const doc = build(badMd);
    const warnings = doc.contentWarnings ?? [];
    const kinds = warnings.map((w) => w.kind);
    expect(kinds).toContain('overlayOutsideComposedPage');
    expect(kinds).toContain('overlayFrameUnknown');
    expect(kinds).toContain('overlayRegionMissing');
    expect(kinds).toContain('overlayRegionOutOfBounds');
    expect(kinds).toContain('overlayRegionOverlap');
    for (const w of warnings) {
      if (w.kind.startsWith('overlay')) {
        expect(formatWarning(w)).toBeTruthy();
      }
    }
  });
});
