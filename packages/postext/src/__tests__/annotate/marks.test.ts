import { describe, expect, it } from 'vitest';
import { buildDocument } from '../../pipeline/index.js';
import { createMeasurementCache } from '../../measure/index.js';
import { rangeRects } from '../../geometry/rangeGeometry.js';
import { contrastRatio } from '../../checks/contrast/colours.js';
import { ANNOTATION_KINDS, DEFAULT_ANNOTATION_COLORS, annotationAt, annotationsSvg, layoutAnnotations, paintAnnotations, type Annotation, type AnnotationShape, type MarkCanvas, type MarkPrimitive } from '../../annotate/index.js';
import type { BoundingBox } from '../../vdt.js';
import type { PostextConfig } from '../../types.js';
import { installSizedStub } from '../vertical/stub.js';

// #1763: marks laid out over the pages, painted and hit-tested.

installSizedStub();

const pt = (value: number) => ({ value, unit: 'pt' as const });
const PARA = 'The keeper walked the hives at dawn, lifting each lid with care and reading the frames for brood, honey and the queen. A hive that hums low in the cold keeps its cluster tight; one that roars at noon wants more room before the flow.';
const MD = ['# The apiary', '', PARA, '', PARA, ''].join('\n');
const config: PostextConfig = {
  locale: 'en',
  page: { width: pt(300), height: pt(420), margins: { top: pt(40), bottom: pt(40), left: pt(50), right: pt(50) } },
  bodyText: { fontSize: pt(10), lineHeight: pt(16), textAlign: 'justify' },
  headings: { balancing: { enabled: false } },
};
const doc = buildDocument({ markdown: MD }, config, createMeasurementCache());
const word = (w: string, nth = 0) => {
  let i = -1;
  for (let k = 0; k <= nth; k++) i = MD.indexOf(w, i + 1);
  return { start: i, end: i + w.length };
};

const HLM = '此開卷第一回也。作者自云：因曾歷過一番夢幻之後，故將真事隱去，而借「通靈」之說，撰此《石頭記》一書也。';
const vdoc = buildDocument({ markdown: [HLM, '', HLM].join('\n') }, {
  locale: 'zh-Hant',
  page: { width: pt(300), height: pt(420), margins: { top: pt(40), right: pt(40), bottom: pt(40), left: pt(40) } },
  bodyText: { fontSize: pt(10), lineHeight: pt(16), textAlign: 'justify' },
  headings: { balancing: { enabled: false } },
  layout: { writingMode: 'vertical-rl' },
}, createMeasurementCache());

const of = <T extends MarkPrimitive['type']>(s: AnnotationShape, type: T) => s.primitives.filter((p): p is Extract<MarkPrimitive, { type: T }> => p.type === type);
const inside = (b: BoundingBox, p: { x: number; y: number }, slack = 0.5) => p.x >= b.x - slack && p.x <= b.x + b.width + slack && p.y >= b.y - slack && p.y <= b.y + b.height + slack;
const overlap = (a: BoundingBox, b: BoundingBox) => a.x < b.x + b.width && b.x < a.x + a.width && a.y < b.y + b.height && b.y < a.y + a.height;
const boxOf = (pts: { x: number; y: number }[]): BoundingBox => {
  const xs = pts.map((p) => p.x);
  const ys = pts.map((p) => p.y);
  return { x: Math.min(...xs), y: Math.min(...ys), width: Math.max(...xs) - Math.min(...xs), height: Math.max(...ys) - Math.min(...ys) };
};

describe('layoutAnnotations', () => {
  it('lays a highlight over each piece, translucent, found by a press on it', () => {
    const range = word('hives at dawn');
    const [shape] = layoutAnnotations(doc, [{ id: 'h1', kind: 'highlight', range }]);
    const pieces = rangeRects(doc, range);
    expect(of(shape!, 'polygon')).toHaveLength(pieces.length);
    expect(of(shape!, 'polygon')[0]!.opacity).toBeCloseTo(0.35);
    expect(shape!.color).toBe(DEFAULT_ANNOTATION_COLORS.highlight);
    const r = pieces[0]!.rect;
    expect(annotationAt([shape!], 0, r.x + r.width / 2, r.y + r.height / 2)).toEqual(['h1']);
    expect(annotationAt([shape!], 0, 1, 1)).toEqual([]);
  });

  it('strikes through the letters, between the top of the line and its baseline', () => {
    const range = word('lifting');
    const [shape] = layoutAnnotations(doc, [{ id: 's', kind: 'strike', range }]);
    const [line] = of(shape!, 'line');
    const piece = rangeRects(doc, range)[0]!;
    expect(line!.from.y).toBeCloseTo(line!.to.y, 6);
    expect(line!.from.y).toBeGreaterThan(piece.rect.y);
    expect(line!.from.y).toBeLessThan(piece.baseline[0].y);
    expect(line!.from.x).toBeCloseTo(piece.rect.x, 6);
    expect(line!.to.x).toBeCloseTo(piece.rect.x + piece.rect.width, 6);
  });

  it('underlines under the baseline', () => {
    const range = word('honey');
    const [shape] = layoutAnnotations(doc, [{ id: 'u', kind: 'underline', range }]);
    const piece = rangeRects(doc, range)[0]!;
    expect(of(shape!, 'line')[0]!.from.y).toBeGreaterThan(piece.baseline[0].y);
  });

  it('writes a replacement over the struck words, in the leading above them', () => {
    const range = word('brood');
    const [shape] = layoutAnnotations(doc, [{ id: 'r', kind: 'replace', range, text: 'young bees' }]);
    const piece = rangeRects(doc, range)[0]!;
    const [text] = of(shape!, 'text');
    expect(text!.text).toBe('young bees');
    // Its baseline stands clear above the struck letters' tops.
    expect(text!.at.y).toBeLessThan(piece.baseline[0].y - piece.fontSize * 0.6);
    expect(text!.at.x).toBeCloseTo(piece.rect.x + piece.rect.width / 2, 6);
    expect(of(shape!, 'line')).toHaveLength(1);
  });

  it('pushes two replacements on one line apart', () => {
    const shapes = layoutAnnotations(doc, [
      { id: 'a', kind: 'replace', range: word('hives'), text: 'the long rows of hives' },
      { id: 'b', kind: 'replace', range: word('at'), text: 'just after' },
    ]);
    const [ta, tb] = shapes.map((s) => s.hitAreas[s.hitAreas.length - 1]!);
    expect(overlap(boxOf(ta!), boxOf(tb!))).toBe(false);
    expect(of(shapes[1]!, 'text')[0]!.at.x).toBeGreaterThan(of(shapes[0]!, 'text')[0]!.at.x);
  });

  it('marks an insertion with a caret under the line and the text over it', () => {
    const at = word('dawn').end;
    const [shape] = layoutAnnotations(doc, [{ id: 'i', kind: 'insert', range: { start: at, end: at }, text: ' and dusk' }]);
    const [wedge] = of(shape!, 'polygon');
    const piece = rangeRects(doc, word('dawn'))[0]!;
    // The wedge's point is at the end of "dawn", at the foot of the line.
    expect(wedge!.points[0]!.x).toBeCloseTo(piece.rect.x + piece.rect.width, 3);
    expect(Math.max(...wedge!.points.map((p) => p.y))).toBeGreaterThan(piece.rect.y + piece.rect.height);
    expect(of(shape!, 'text')[0]!.text).toBe(' and dusk');
  });

  it('flags notes in the margin, clear of the text and of each other, with a leader', () => {
    const notes: Annotation[] = ['keeper', 'walked', 'hives', 'dawn', 'lifting'].map((w, i) => ({ id: `n${i}`, kind: 'note' as const, range: word(w), label: String(i + 1) }));
    const shapes = layoutAnnotations(doc, notes);
    const page = doc.pages[0]!;
    const flags = shapes.map((s) => boxOf(of(s, 'polygon').find((p) => p.fill === s.color && p.opacity === undefined)!.points));
    const text = rangeRects(doc, word(PARA.slice(0, 40)));
    for (const f of flags) {
      expect(inside({ x: 0, y: 0, width: page.width, height: page.height }, { x: f.x, y: f.y })).toBe(true);
      for (const t of text) expect(overlap(f, t.rect)).toBe(false);
    }
    for (let i = 0; i < flags.length; i++) for (let j = i + 1; j < flags.length; j++) expect(overlap(flags[i]!, flags[j]!)).toBe(false);
    expect(shapes.every((s) => of(s, 'line').some((l) => l.dash?.length))).toBe(true);
    expect(of(shapes[2]!, 'text').map((t) => t.text)).toEqual(['3']);
  });

  it('cuts a long note label short to keep its flag in the margin', () => {
    const [shape] = layoutAnnotations(doc, [{ id: 'n', kind: 'note', range: word('queen'), label: 'Which queen does the keeper mean here?' }], { measure: (t, font) => t.length * Number(/([\d.]+)px/.exec(font)![1]) * 0.55 });
    const page = doc.pages[0]!;
    const area = page.contentArea;
    const flag = boxOf(of(shape!, 'polygon').find((p) => p.fill === shape!.color && p.opacity === undefined)!.points);
    const [label] = of(shape!, 'text');
    expect(label!.text.endsWith('…')).toBe(true);
    expect(label!.text.length).toBeLessThan(20);
    const inLeft = flag.x + flag.width <= area.x;
    const inRight = flag.x >= area.x + area.width;
    expect(inLeft || inRight).toBe(true);
  });

  it('boxes a range with an outline', () => {
    const [shape] = layoutAnnotations(doc, [{ id: 'b', kind: 'box', range: word('queen') }]);
    const [poly] = of(shape!, 'polygon');
    expect(poly!.fill).toBeUndefined();
    expect(poly!.stroke).toBe(DEFAULT_ANNOTATION_COLORS.box);
  });

  it('gives one shape per page for a range over two pages, and none off the pages', () => {
    const range = { start: MD.indexOf(PARA), end: MD.length };
    const shapes = layoutAnnotations(doc, [{ id: 'all', kind: 'highlight', range }, { id: 'front', kind: 'highlight', range: { start: 0, end: 0 } }]);
    const pages = new Set(rangeRects(doc, range).map((p) => p.pageIndex));
    expect(shapes.filter((s) => s.id === 'all')).toHaveLength(pages.size);
    expect(shapes.some((s) => s.id === 'front')).toBe(false);
  });

  it('turns the marks with the text on a vertical page', () => {
    const range = { start: 8, end: 14 };
    const shapes = layoutAnnotations(vdoc, [
      { id: 's', kind: 'strike', range },
      { id: 'n', kind: 'note', range },
      { id: 'r', kind: 'replace', range, text: '改' },
    ]);
    const [strike] = of(shapes[0]!, 'line');
    // Down the column: x stays, y runs.
    expect(Math.abs(strike!.to.x - strike!.from.x)).toBeLessThan(0.01);
    expect(Math.abs(strike!.to.y - strike!.from.y)).toBeGreaterThan(20);
    // The replacement stands upright, a character at a time down the
    // column, beside the struck one.
    const chars = of(shapes[2]!, 'text');
    expect(chars.map((c) => c.text).join('')).toBe('改');
    expect(chars.every((c) => !c.angle)).toBe(true);
    // In the leading on the column's right, clear of its glyphs.
    const piece = rangeRects(vdoc, range)[0]!;
    const col = boxOf(piece.quad);
    expect(chars[0]!.at.x).toBeGreaterThan(col.x + col.width / 2 + piece.fontSize / 2);
    // The note's flag goes to the head or the foot of the page.
    const page = vdoc.pages[0]!;
    const flag = boxOf(of(shapes[1]!, 'polygon').find((p) => p.opacity === undefined)!.points);
    const pieces = rangeRects(vdoc, range);
    expect(flag.y + flag.height < Math.min(...pieces.map((p) => p.rect.y)) || flag.y > Math.max(...pieces.map((p) => p.rect.y + p.rect.height))).toBe(true);
    expect(flag.y >= 0 && flag.y + flag.height <= page.height).toBe(true);
  });
});

describe('painting', () => {
  const shapes = layoutAnnotations(doc, [
    { id: 'h', kind: 'highlight', range: word('hives') },
    { id: 'r', kind: 'replace', range: word('brood'), text: 'young <bees>' },
    { id: 'n', kind: 'note', range: word('queen') },
  ]);

  it('writes an SVG of the page with a group per mark, text escaped', () => {
    const svg = annotationsSvg(shapes, doc.pages[0]!, { pageIndex: 0 });
    expect(svg.startsWith('<svg xmlns="http://www.w3.org/2000/svg"')).toBe(true);
    expect(svg.match(/<g data-annotation=/g)).toHaveLength(shapes.filter((s) => s.pageIndex === 0).length);
    expect(svg).toContain('young &lt;bees&gt;');
    expect(svg).toContain('data-kind="replace"');
  });

  it('paints every primitive on a canvas, scaled', () => {
    const calls: string[] = [];
    const ctx = new Proxy({} as Record<string, unknown>, {
      get: (t, k: string) => (k in t ? t[k] : (...args: unknown[]) => { calls.push(`${k}(${args.length})`); }),
      set: (t, k: string, v) => { t[k] = v; return true; },
    }) as unknown as MarkCanvas;
    paintAnnotations(ctx, shapes, { scale: 2 });
    expect(calls).toContain('scale(2)');
    expect(calls.filter((c) => c.startsWith('fillText'))).toHaveLength(2);
    expect(calls.filter((c) => c === 'save(0)').length).toBe(calls.filter((c) => c === 'restore(0)').length);
  });
});

describe('default colours', () => {
  it('reach 3:1 against white paper and against dark paper', () => {
    for (const kind of ANNOTATION_KINDS) {
      const c = DEFAULT_ANNOTATION_COLORS[kind];
      expect(contrastRatio(c, '#ffffff'), `${kind} on white`).toBeGreaterThanOrEqual(3);
      expect(contrastRatio(c, '#1e1e1e'), `${kind} on dark`).toBeGreaterThanOrEqual(3);
    }
  });
});
