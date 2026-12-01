import { describe, expect, it } from 'vitest';
import { markShapes, pageShapes, placeTags, tagText, TAG_MAX_CHARS, type ReviewShape, type ReviewTag } from './reviewMarkLayout.js';
import type { RangePiece } from './reviewGeometry.js';

// A suggestion drawn on its text as a proofreader marks a proof: struck
// through, a caret, a tag with the new text, a tint and a flag; tags kept
// from covering each other.

const piece = (x1: number, x2: number, y = 100, height = 20): RangePiece => ({ x1, x2, y, height, baseline: y + 15 });
const of = <T extends ReviewShape['type']>(shapes: ReviewShape[], type: T) => shapes.filter((s): s is Extract<ReviewShape, { type: T }> => s.type === type);

describe('markShapes', () => {
  it('strikes a deletion through each piece of its lines, and writes nothing', () => {
    const shapes = markShapes({ kind: 'supresion', text: '', selected: false, pieces: [piece(50, 300), piece(40, 120, 124)] }, 1);
    const lines = of(shapes, 'line');
    expect(lines).toHaveLength(2);
    expect(lines[0]).toMatchObject({ x1: 50, x2: 300 });
    expect(lines[1]).toMatchObject({ x1: 40, x2: 120 });
    // Through the small letters: above the baseline, inside the line.
    for (const [l, p] of [[lines[0]!, 100], [lines[1]!, 124]] as const) {
      expect(l.y1).toBeGreaterThan(p);
      expect(l.y1).toBeLessThan(p + 15);
    }
    expect(of(shapes, 'tag')).toHaveLength(0);
  });

  it('strikes a replacement and tags the new text above its last line', () => {
    const shapes = markShapes({ kind: 'sustitucion', text: 'grave', selected: false, pieces: [piece(200, 260)] }, 1);
    expect(of(shapes, 'line')).toHaveLength(1);
    const [tag] = of(shapes, 'tag');
    expect(tag).toMatchObject({ text: 'grave', x: 200 });
    // Above the text, mostly in the space before the line.
    expect(tag!.y).toBeLessThan(100);
    expect(tag!.y + tag!.height).toBeLessThan(100 + 20 * 0.5);
  });

  it('puts a caret at an insertion point, the text in a tag', () => {
    const shapes = markShapes({ kind: 'insercion', text: 'muy ', selected: false, pieces: [piece(180, 180)] }, 1);
    const [caret] = of(shapes, 'caret');
    expect(caret).toMatchObject({ x: 180, y: 115 });
    expect(of(shapes, 'tag')[0]!.text).toBe('muy');
    expect(of(shapes, 'line')).toHaveLength(0);
  });

  it('tints a comment and flags its end, with no tag', () => {
    const shapes = markShapes({ kind: 'comentario', text: '¿Fuente?', selected: false, pieces: [piece(10, 90)] }, 1);
    const rects = of(shapes, 'rect');
    expect(rects).toHaveLength(2);
    expect(rects[0]).toMatchObject({ x: 10, width: 80, height: 20 });
    // The flag sits on the end of the text.
    expect(rects[1]!.x).toBeLessThan(90);
    expect(rects[1]!.x + rects[1]!.width).toBeGreaterThan(90);
    expect(of(shapes, 'tag')).toHaveLength(0);
  });

  it('draws the selected one stronger', () => {
    const plain = markShapes({ kind: 'supresion', text: '', selected: false, pieces: [piece(0, 50)] }, 1);
    const strong = markShapes({ kind: 'supresion', text: '', selected: true, pieces: [piece(0, 50)] }, 1);
    expect(of(strong, 'line')[0]!.width).toBeGreaterThan(of(plain, 'line')[0]!.width);
    expect(of(strong, 'rect')).toHaveLength(1);
    expect(of(plain, 'rect')).toHaveLength(0);
  });

  it('draws nothing without pieces', () => {
    expect(markShapes({ kind: 'sustitucion', text: 'x', selected: false, pieces: [] }, 1)).toEqual([]);
  });
});

describe('tags', () => {
  it('shows a long text on one line, cut', () => {
    const cut = tagText('a'.repeat(100));
    expect(cut).toHaveLength(TAG_MAX_CHARS);
    expect(cut.endsWith('…')).toBe(true);
    expect(tagText('  dos\nlíneas  ')).toBe('dos líneas');
  });

  const tag = (x: number, y: number, text = 'texto nuevo', selected = false): ReviewTag => ({ type: 'tag', x, y, width: 60, height: 14, fontSize: 10, text, selected });
  const clear = (tags: ReviewTag[]) => tags.every((a, i) => tags.every((b, j) => i === j || a.x + a.width <= b.x || b.x + b.width <= a.x || a.y + a.height <= b.y || b.y + b.height <= a.y));

  it('leaves tags that do not meet where they are', () => {
    const placed = placeTags([tag(10, 80), tag(200, 80)], 600);
    expect(placed.map((t) => [t.x, t.y])).toEqual([[10, 80], [200, 80]]);
  });

  it('stacks tags that meet upwards', () => {
    const placed = placeTags([tag(10, 80), tag(30, 80), tag(50, 82)], 600);
    expect(clear(placed)).toBe(true);
    expect(placed.map((t) => t.x)).toEqual([10, 30, 50]);
    expect(placed[1]!.y).toBeLessThan(placed[0]!.y);
  });

  it('keeps the selected one in its place', () => {
    const placed = placeTags([tag(10, 80), tag(20, 80, 'elegida', true)], 600);
    expect(placed.find((t) => t.selected)).toMatchObject({ x: 20, y: 80 });
    expect(clear(placed)).toBe(true);
  });

  it('makes a tag smaller and shorter where stacking runs out of page', () => {
    const many = [0, 1, 2, 3, 4].map((i) => tag(10 + i, 2, 'una sustitución larga'));
    const placed = placeTags(many, 600);
    expect(placed.some((t) => t.fontSize < 10 && t.text.length < 'una sustitución larga'.length)).toBe(true);
  });

  it('keeps a tag inside the page across', () => {
    const [t] = placeTags([tag(580, 80)], 600);
    expect(t!.x + t!.width).toBeLessThanOrEqual(600);
    const [u] = placeTags([tag(-5, -3)], 600);
    expect(u).toMatchObject({ x: 0, y: 0 });
  });

  it('draws the tags of a page over its marks, none covering another', () => {
    const shapes = pageShapes([
      { kind: 'sustitucion', text: 'primera', selected: false, pieces: [piece(100, 140)] },
      { kind: 'insercion', text: 'segunda', selected: false, pieces: [piece(110, 110)] },
      { kind: 'supresion', text: '', selected: false, pieces: [piece(300, 350)] },
    ], 600);
    const firstTag = shapes.findIndex((s) => s.type === 'tag');
    expect(shapes.slice(firstTag).every((s) => s.type === 'tag')).toBe(true);
    expect(clear(of(shapes, 'tag'))).toBe(true);
  });
});
