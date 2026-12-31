// Reference drawing used only in the 1.x checkout.
import type { ScoreItem, ScoreRenderOptions, ScoreSystem } from './types.js';
import type { NativeSession } from '../session/index.js';
import { readSystem, type Drawing } from './drawing.js';
import { flattenVerovioSvg, itemsToSvg } from './flatten.js';
import { measureTextWidth } from '../measure/canvas.js';
import { buildFontString } from '../measure/font.js';

export function prepareDrawing(): void {}
export function drawingRevision(): number { return 0; }

export function drawSystem(session: NativeSession | undefined, svg: string, options: ScoreRenderOptions, width: number): Drawing | null {
  if (session?.capabilities().scoreSystem) return readSystem(session, svg, options, width, false);
  const system = toSystem(svg, options, width);
  return system ? { system, left: itemsMinX(system.items, system.textFont) } : null;
}

const COORD_RUN_RE = /[MLCQST]([^A-Za-z]*)/g;

/** The width of a word set in `textFont` (about half an em per character
 *  where nothing measures). */
function wordWidth(text: string, sizePx: number, bold: boolean, italic: boolean, textFont: string): number {
  try {
    const w = measureTextWidth(text, buildFontString(textFont, sizePx, bold ? 'bold' : 'normal', italic ? 'italic' : 'normal'));
    if (w > 0) return w;
  } catch {
    // No measuring context: the estimate below.
  }
  return text.length * sizePx * 0.5;
}

/** The leftmost x a system paints at: its paths' points, and the start of
 *  its words. A bar number at a system start is centred on the staves'
 *  left edge, so half of it stands left of them (#1310). */
function itemsMinX(items: readonly ScoreItem[], textFont: string): number {
  let min = Infinity;
  for (const it of items) {
    if (it.type === 'text') {
      const w = it.anchor ? wordWidth(it.text, it.sizePx, it.bold, it.italic, textFont) : 0;
      const left = it.anchor === 'middle' ? it.x - w / 2 : it.anchor === 'end' ? it.x - w : it.x;
      if (left < min) min = left;
      continue;
    }
    for (const m of it.d.matchAll(COORD_RUN_RE)) {
      const nums = m[1]!.trim().split(/[\s,]+/).filter(Boolean).map(Number);
      for (let k = 0; k < nums.length; k += 2) if (nums[k]! < min) min = nums[k]!;
    }
  }
  return Number.isFinite(min) ? min : 0;
}

/** The face Verovio measures words in when it spaces the notes. */
const ENGRAVER_TEXT_FONT = 'Times New Roman';

/**
 * A word of several runs (a chord symbol and its raised figure) as one item
 * per run, each at its size and baseline, laid side by side by their widths
 * in `textFont`.
 */
function layOutRuns(items: ScoreItem[], textFont: string): ScoreItem[] {
  if (!items.some((it) => it.type === 'text' && it.runs)) return items;
  const out: ScoreItem[] = [];
  for (const it of items) {
    if (it.type !== 'text' || !it.runs) { out.push(it); continue; }
    const widths = it.runs.map((r) => r.dx + wordWidth(r.text, r.sizePx, r.bold ?? it.bold, r.italic ?? it.italic, textFont));
    const total = widths.reduce((a, b) => a + b, 0);
    let x = it.anchor === 'middle' ? it.x - total / 2 : it.anchor === 'end' ? it.x - total : it.x;
    it.runs.forEach((r, i) => {
      x += r.dx;
      out.push({ type: 'text', x, y: it.y + r.rise, text: r.text, sizePx: r.sizePx, bold: r.bold ?? it.bold, italic: r.italic ?? it.italic });
      x += widths[i]! - r.dx;
    });
  }
  return out;
}

/**
 * Words set in `textFont` at the room the engraver gave them: it spaces
 * lyrics and directions by its own (Times) metrics, so a wider face would
 * run one syllable into the next. A word wider in `textFont` than in Times
 * is set that much smaller. Without a measuring context (a bare Node
 * process) the words are left as they are.
 */
function fitWords(items: ScoreItem[], textFont: string): ScoreItem[] {
  if (textFont === ENGRAVER_TEXT_FONT) return items;
  try {
    return items.map((it) => {
      if (it.type !== 'text') return it;
      const weight = it.bold ? 'bold' : 'normal';
      const style = it.italic ? 'italic' : 'normal';
      const planned = measureTextWidth(it.text, buildFontString(ENGRAVER_TEXT_FONT, 100, weight, style));
      const actual = measureTextWidth(it.text, buildFontString(textFont, 100, weight, style));
      if (!(planned > 0) || !(actual > planned * 1.01)) return it;
      return { ...it, sizePx: it.sizePx * (planned / actual) };
    });
  } catch {
    return items;
  }
}

const DEFAULT_TEXT_FONT = 'Times New Roman, serif';

function toSystem(svg: string, o: ScoreRenderOptions, widthPx: number): ScoreSystem | null {
  const flat = flattenVerovioSvg(svg, widthPx, o.barNumbers === 'none' ? { skipClasses: ['mNum'] } : undefined);
  if (!flat) return null;
  const textFont = o.textFont || DEFAULT_TEXT_FONT;
  const items = fitWords(layOutRuns(flat.items, textFont), textFont);
  return {
    widthPx,
    heightPx: flat.heightPx,
    items,
    // Every backend paints the same words: HTML, PDF and EPUB from this SVG.
    svg: itemsToSvg(items, widthPx, flat.heightPx, 'currentColor', textFont),
    textFont,
  };
}
