/**
 * The guides a print-on-demand cover calculator draws over its template
 * (#1776): the trim, the folds and panel edges, the safe areas and the box
 * a platform keeps for its barcode, in sheet mm; and a painter that draws
 * them on any 2D canvas, for a proof picture of the sheet.
 */

import type { SheetRect } from '../types/output/cover.js';
import type { ProductionSheet } from './geometry.js';

export type GuideFamily = 'trim' | 'folds' | 'safe' | 'barcode';
export const GUIDE_FAMILIES: readonly GuideFamily[] = ['trim', 'folds', 'safe', 'barcode'];

export const GUIDE_COLOR: Readonly<Record<GuideFamily, string>> = {
  trim: '#e5484d',
  folds: '#d63a8a',
  safe: '#2b9fd6',
  barcode: '#f5a524',
};

export type GuideShape =
  | { family: GuideFamily; kind: 'line'; x1: number; y1: number; x2: number; y2: number; dashed?: boolean }
  | { family: GuideFamily; kind: 'rect'; rect: SheetRect; dashed?: boolean; filled?: boolean };

/** Every guide of a built sheet, in sheet mm: the trim, each fold or panel
 *  edge inside it once, every zone's safe area, the barcode box. */
export function coverGuideShapes(built: { sheet: ProductionSheet; barcodeBox?: SheetRect | undefined }): GuideShape[] {
  const { sheet } = built;
  const t = sheet.trim;
  const out: GuideShape[] = [{ family: 'trim', kind: 'rect', rect: t }];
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
  return out;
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
 *  hand rather than through save() and restore() (contextState.ts). */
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
    g.strokeRect(r.x * k, r.y * k, r.width * k, r.height * k);
  }
  g.setLineDash([]);
  Object.assign(g, was);
}
