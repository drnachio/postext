// Two columns with dots to join.
import type { DesignElement } from '../../types.js';
import { textElement, pathElement, drawnBox } from '../designs.js';
import { dimPt } from '../expand.js';
import type { GridBoxInput, GridBox } from '../grids.js';
import { r } from './common.js';
import { plain, type Run } from '../text.js';
import type { DesignSource } from '../../parse/types.js';
import { BREAK_PLACEHOLDER } from '../../parse/inlineFormatting.js';
import { buildFontString } from '../../measure/index.js';
import { flowTextWidth } from '../../measure/vertical.js';
import { layoutText } from '../../design/layout/text.js';

/** A circle path (two arcs) of radius `rad` at (x, y). */
const circle = (x: number, y: number, rad: number): string => `M${r(x - rad)} ${r(y)}A${r(rad)} ${r(rad)} 0 1 0 ${r(x + rad)} ${r(y)}A${r(rad)} ${r(rad)} 0 1 0 ${r(x - rad)} ${r(y)}Z`;

/**
 * The text of `run` as a drawing sets it. In the editing layout a forced
 * break starts a row of its own (#1867), and takes the spaces typed before
 * it, as it does in a title; a drawing in print sets the text on as it
 * did. `sourceMap` keeps the place of each character drawn.
 */
function drawnText(run: Run, editing: boolean | undefined): { text: string; sourceMap: number[] } {
  const text = plain(run);
  if (!editing || !text.includes(BREAK_PLACEHOLDER) || text.length !== run.sourceMap.length) return { text, sourceMap: run.sourceMap };
  let out = '';
  const sourceMap: number[] = [];
  for (let k = 0; k < text.length; k++) {
    if (text[k] === ' ') {
      let n = k;
      while (text[n] === ' ') n++;
      if (text[n] === BREAK_PLACEHOLDER) {
        k = n - 1;
        continue;
      }
    }
    out += text[k] === BREAK_PLACEHOLDER ? '\n' : text[k];
    sourceMap.push(run.sourceMap[k]!);
  }
  return { text: out, sourceMap };
}

// --- Match ---------------------------------------------------------------------

export function matchBox(input: GridBoxInput): GridBox {
  const { style } = input;
  const left = (input.left ?? []).map((run) => drawnText(run, input.editing).text);
  const right = (input.right ?? []).map((run) => drawnText(run, input.editing).text);
  // Where the words of each side are written: a caret stands among them.
  const sources: Record<string, DesignSource> = {};
  const written = (id: string, run: Run | undefined, text: string, prefix: number): void => {
    // An empty side in the editing layout: the place its words are typed
    // at (#1863).
    if (run && run.text === '' && run.place !== undefined && text === '') {
      sources[id] = { text: '', sourceMap: [], place: run.place };
      return;
    }
    if (!run || run.sourceMap.length !== run.text.length || run.text === '') return;
    const drawn = drawnText(run, input.editing);
    if (drawn.text !== text.slice(prefix)) return;
    sources[id] = {
      text, sourceMap: [...new Array<number>(prefix).fill(drawn.sourceMap[0] ?? run.sourceMap[0]!), ...drawn.sourceMap], ...(prefix > 0 ? { prefix } : {}),
      ...(input.editing && run.breakEnd !== undefined && text.endsWith('\n') ? { sourceEnd: run.breakEnd } : {}),
    };
  };
  const rightText = (i: number): string | undefined => (right[i] === undefined ? undefined : (input.labels?.[i] && style.match.look === 'letters' ? `${input.labels[i]} ` : '') + right[i]);
  const size = input.bodySizePt;
  const w = input.measurePt;
  const gap = Math.min(w * 0.3, dimPt(style.match.gap, size));
  const colW = (w - gap) / 2;
  const dot = dimPt(style.match.dotSize, size) / 2;
  const rows = Math.max(left.length, right.length);
  // Lines a text takes in its column, estimated from its length; and at
  // least the lines it is set in, its words wrapped and divided as the cell
  // sets them (#2208), so no row runs into the next.
  const perLine = Math.max(8, Math.floor(colW / (size * 0.5)));
  const linesOf = (t: string | undefined): number => (t ?? '').split('\n').reduce((n, row) => n + Math.max(1, Math.ceil(row.length / perLine)), 0);
  const cellW = colW - dot * 4;
  const px = (input.dpi ?? 72) / 72;
  const font = input.font !== undefined ? buildFontString(input.font, size * px) : undefined;
  const setLines = (t: string | undefined): number => (font === undefined || !t ? 0 : layoutText(t, (s) => flowTextWidth(s, font), 1, 'wrap', cellW * px, true).lines.length);
  const rowLines = Array.from({ length: rows }, (_, i) => Math.max(Math.min(3, Math.max(linesOf(left[i]), linesOf(right[i]))), setLines(left[i]), setLines(rightText(i))));
  const pad = size * 0.45;
  const rowH = rowLines.map((n) => n * input.lineHeightPt + pad);
  const tops: number[] = [];
  let y = 0;
  for (const h of rowH) { tops.push(y); y += h; }
  const height = y;
  const els: DesignElement[] = [];
  const lx = colW - dot * 1.5;
  const rx = colW + gap + dot * 1.5;
  let dots = '';
  for (let i = 0; i < rows; i++) {
    const cy = tops[i]! + rowH[i]! / 2;
    if (left[i] !== undefined) {
      els.push(textElement(`l${i}`, left[i]!, 0, tops[i]!, cellW, rowH[i]!, size, { align: 'end', overflow: 'wrap', hyphenate: true, lineHeight: { value: input.lineHeightPt, unit: 'pt' }, ...(input.font ? { fontFamily: input.font } : {}) }));
      written(`l${i}`, input.left?.[i], left[i]!, 0);
      dots += circle(lx, cy, dot);
    }
    if (right[i] !== undefined) {
      const label = input.labels?.[i] && style.match.look === 'letters' ? `${input.labels[i]} ` : '';
      els.push(textElement(`r${i}`, rightText(i)!, colW + gap + dot * 4, tops[i]!, cellW, rowH[i]!, size, { align: 'start', overflow: 'wrap', hyphenate: true, lineHeight: { value: input.lineHeightPt, unit: 'pt' }, ...(input.font ? { fontFamily: input.font } : {}) }));
      written(`r${i}`, input.right?.[i], label + right[i]!, label.length);
      dots += circle(rx, tops[i]! + rowH[i]! / 2, dot);
    }
  }
  els.push(pathElement('dots', dots, w, height, style.match.color, 0.1, { fill: style.match.color }));
  if (input.links) {
    let d = '';
    input.links.forEach((pos, i) => {
      d += `M${r(lx)} ${r(tops[i]! + rowH[i]! / 2)}L${r(rx)} ${r(tops[pos]! + rowH[pos]! / 2)}`;
    });
    els.push(pathElement('links', d, w, height, style.answers.color, 1.1));
  }
  const box = drawnBox(input.id, els, height) as GridBox;
  if (Object.keys(sources).length > 0) box.sources = sources;
  box.info = { kind: 'match', rows, cols: 2, cellPt: 0, xPt: lx, yPt: 0, rowsPt: tops.map((t, i) => t + rowH[i]! / 2), dotsPt: [lx, rx], ...(input.rtl ? { rtl: true as const } : {}) };
  return box;
}
