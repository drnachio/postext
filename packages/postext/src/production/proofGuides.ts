/**
 * The guides a print-on-demand cover calculator draws over its template
 * (#1776): the trim, the folds and panel edges, the safe areas and the box
 * a platform keeps for its barcode, in sheet mm, and the sheet's bleed
 * edge when it is asked for (#1799); and a painter that draws them on any
 * 2D canvas, for a proof picture of the sheet.
 */

import type { SheetRect } from '../types/output/cover.js';
import type { ProductionSheet } from './geometry.js';

/** A kind of guide: the trim, the folds and panel edges inside it, the
 *  safe areas, a platform's barcode box, and the bleed edge (the edge of
 *  the sheet, where the bleed or a case's turn-in ends). */
export type GuideFamily = 'trim' | 'folds' | 'safe' | 'barcode' | 'bleed';

/** Every family there is, for a host's switches. `'bleed'` is the last
 *  one: it came after the others (#1799). */
export const GUIDE_FAMILIES: readonly GuideFamily[] = ['trim', 'folds', 'safe', 'barcode', 'bleed'];

/** The families `coverGuideShapes` gives when none are named: every one
 *  but the bleed edge, which a host has to ask for. */
export const DEFAULT_GUIDE_FAMILIES: readonly GuideFamily[] = ['trim', 'folds', 'safe', 'barcode'];

export const GUIDE_COLOR: Readonly<Record<GuideFamily, string>> = {
  trim: '#e5484d',
  folds: '#d63a8a',
  safe: '#2b9fd6',
  barcode: '#f5a524',
  bleed: '#30a46c',
};

export type GuideShape =
  | { family: GuideFamily; kind: 'line'; x1: number; y1: number; x2: number; y2: number; dashed?: boolean }
  | { family: GuideFamily; kind: 'rect'; rect: SheetRect; dashed?: boolean; filled?: boolean };

/**
 * The guides of a built sheet, in sheet mm: the trim, each fold or panel
 * edge inside it once, every zone's safe area, the barcode box.
 *
 * `families` names the ones wanted. Left out, they are
 * `DEFAULT_GUIDE_FAMILIES`: all but `'bleed'`, so a call that names none
 * gives what it gave before that family existed. With `'bleed'` (or
 * `GUIDE_FAMILIES`, for all of them) the sheet's own edge comes first, as
 * one rectangle: the end of the bleed on a softcover, a jacket and an
 * endpaper, and of the turn-in on a case. A sheet without bleed (a
 * picture of the front cover for a screen) has none.
 */
export function coverGuideShapes(
  built: { sheet: ProductionSheet; barcodeBox?: SheetRect | undefined },
  families: readonly GuideFamily[] = DEFAULT_GUIDE_FAMILIES,
): GuideShape[] {
  const { sheet } = built;
  const t = sheet.trim;
  const out: GuideShape[] = [];
  if (sheet.bleed > 0) out.push({ family: 'bleed', kind: 'rect', rect: { x: 0, y: 0, width: sheet.width, height: sheet.height } });
  out.push({ family: 'trim', kind: 'rect', rect: t });
  const xs = new Set<number>();
  const vertical = (x: number) => {
    const key = Math.round(x * 1000) / 1000;
    if (key <= t.x + 0.01 || key >= t.x + t.width - 0.01 || xs.has(key)) return;
    xs.add(key);
    out.push({ family: 'folds', kind: 'line', x1: key, y1: t.y, x2: key, y2: t.y + t.height });
  };
  for (const l of sheet.lines) vertical(l.x);
  for (const z of sheet.zones) {
    vertical(z.rect.x);
    vertical(z.rect.x + z.rect.width);
  }
  for (const z of sheet.zones) out.push({ family: 'safe', kind: 'rect', rect: z.safe, dashed: true });
  if (built.barcodeBox) out.push({ family: 'barcode', kind: 'rect', rect: built.barcodeBox, filled: true });
  return out.filter((s) => families.includes(s.family));
}

/** What of a 2D canvas context the painter uses: a browser's, an
 *  offscreen one or Node's. */
export interface GuideCanvas {
  beginPath(): void;
  moveTo(x: number, y: number): void;
  lineTo(x: number, y: number): void;
  stroke(): void;
  strokeRect(x: number, y: number, w: number, h: number): void;
  fillRect(x: number, y: number, w: number, h: number): void;
  setLineDash(segments: number[]): void;
  lineWidth: number;
  strokeStyle: unknown;
  fillStyle: unknown;
}

/** The guides painted on a canvas whose (0, 0) is the sheet's corner, at
 *  `k` px per mm. No text is drawn, so the state is set and put back by
 *  hand rather than through save() and restore() (contextState.ts). The
 *  bleed edge is the canvas's own edge on a proof of the whole sheet: its
 *  line is drawn just inside it, so none of its width is cut off. */
export function paintGuides(g: GuideCanvas, shapes: readonly GuideShape[], k: number): void {
  const was = { lineWidth: g.lineWidth, strokeStyle: g.strokeStyle, fillStyle: g.fillStyle };
  g.lineWidth = Math.max(1, k * 0.25);
  for (const s of shapes) {
    g.strokeStyle = GUIDE_COLOR[s.family];
    g.setLineDash(s.dashed ? [k * 1.5, k * 1.5] : []);
    if (s.kind === 'line') {
      g.beginPath();
      g.moveTo(s.x1 * k, s.y1 * k);
      g.lineTo(s.x2 * k, s.y2 * k);
      g.stroke();
      continue;
    }
    const r = s.rect;
    if (s.filled) {
      g.fillStyle = `${GUIDE_COLOR[s.family]}55`;
      g.fillRect(r.x * k, r.y * k, r.width * k, r.height * k);
    }
    const inset = s.family === 'bleed' ? g.lineWidth / 2 : 0;
    g.strokeRect(r.x * k + inset, r.y * k + inset, r.width * k - 2 * inset, r.height * k - 2 * inset);
  }
  g.setLineDash([]);
  Object.assign(g, was);
}
