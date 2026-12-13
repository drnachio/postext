// The formula a selection points at (#1978): the one round the editor's
// caret, read from the Markdown as the parser reads it (`$…$` inline,
// `$$…$$` on a line of its own or between two `$$` lines), or the one a
// selection on a page picked, read from the laid-out block. Pure.

import type { VDTBlock, VDTDocument, VDTLine } from 'postext';
import type { PageSelection } from '../../../../selection/pageSelection.js';

/** One formula: its TeX, whether it is set as a display, and where it is
 *  written (Markdown offsets, delimiters included) when it was found there. */
export interface PickedFormula {
  tex: string;
  display: boolean;
  start?: number;
  end?: number;
}

const FENCE = /^\s{0,3}(`{3,}|~{3,})/;

/** The inline formula of `line` (starting at `from`) round `offset`. */
function inlineAt(line: string, from: number, offset: number): PickedFormula | null {
  let i = 0;
  while (i < line.length) {
    const ch = line[i]!;
    if (ch === '\\' && line[i + 1] === '$') { i += 2; continue; }
    if (ch === '`') {
      // A code span: what it holds is code, not maths.
      let run = 1;
      while (line[i + run] === '`') run++;
      const close = line.indexOf('`'.repeat(run), i + run);
      if (close < 0) { i += run; continue; }
      i = close + run;
      continue;
    }
    if (ch !== '$') { i++; continue; }
    const wide = line[i + 1] === '$';
    const open = wide ? 2 : 1;
    let j = i + open;
    let found = -1;
    while (j < line.length) {
      if (line[j] === '\\' && line[j + 1] === '$') { j += 2; continue; }
      if (line[j] === '$' && (!wide || line[j + 1] === '$')) { found = j; break; }
      j++;
    }
    if (found < 0) { i += open; continue; }
    const start = from + i;
    const end = from + found + open;
    if (offset >= start && offset <= end) {
      const tex = line.slice(i + open, found).trim();
      return tex ? { tex, display: false, start, end } : null;
    }
    if (start > offset) return null;
    i = found + open;
  }
  return null;
}

/** The formula of `markdown` round the caret at `offset`, or null. A line
 *  that is only `$$…$$` is a display; `$$` lines open and close one. Code
 *  blocks hold none. */
export function formulaAtOffset(markdown: string, offset: number): PickedFormula | null {
  if (offset < 0 || offset > markdown.length) return null;
  let fence: string | null = null;
  let display: { start: number; lines: string[] } | null = null;
  let from = 0;
  for (const line of markdown.split('\n')) {
    const to = from + line.length;
    const trimmed = line.trim();
    if (display) {
      if (trimmed === '$$') {
        if (offset >= display.start && offset <= to) {
          const tex = display.lines.join('\n').trim();
          return tex ? { tex, display: true, start: display.start, end: to } : null;
        }
        display = null;
      } else {
        display.lines.push(line);
      }
    } else if (fence) {
      if (line.trim().startsWith(fence)) fence = null;
    } else {
      const f = FENCE.exec(line);
      if (f) {
        fence = f[1]!;
      } else if (trimmed === '$$') {
        display = { start: from + line.indexOf('$$'), lines: [] };
      } else if (trimmed.length > 4 && trimmed.startsWith('$$') && trimmed.endsWith('$$') && !trimmed.slice(2, -2).includes('$$')) {
        const start = from + line.indexOf('$$');
        const end = start + trimmed.length;
        if (offset >= start && offset <= end) {
          const tex = trimmed.slice(2, -2).trim();
          return tex ? { tex, display: true, start, end } : null;
        }
      } else if (offset >= from && offset <= to) {
        return inlineAt(line, from, offset);
      }
    }
    if (from > offset && !display) return null;
    from = to + 1;
  }
  return null;
}

function blockById(doc: VDTDocument, pageIndex: number, id: string): VDTBlock | undefined {
  return doc.pages[pageIndex]?.floats?.find((b) => b.id === id) ?? doc.blocks.find((b) => b.id === id);
}

/** The inline formulas of a line, with where each starts along it. */
function lineFormulas(line: VDTLine): { tex: string; x: number; width: number }[] {
  const out: { tex: string; x: number; width: number }[] = [];
  let x = line.bbox.x;
  for (const seg of line.segments ?? []) {
    if (seg.kind === 'math' && seg.mathRender && !seg.mathRender.error) out.push({ tex: seg.mathRender.tex, x, width: seg.width });
    x += seg.width;
  }
  return out;
}

/** The formula a selection made on a page picked: a display formula's
 *  block, or the inline formula nearest the click in the block picked. */
export function formulaOfSelection(doc: VDTDocument, sel: PageSelection): PickedFormula | null {
  for (const el of sel.chain.slice(sel.level)) {
    if (el.level !== 'block' && el.level !== 'box' && el.level !== 'text') continue;
    const id = el.level === 'text' ? el.id.slice(0, el.id.lastIndexOf('@')) : el.id;
    const block = blockById(doc, sel.pageIndex, id);
    if (!block) continue;
    if (block.mathRender && !block.mathRender.error) return { tex: block.mathRender.tex, display: true };
    const lines = (block.lines ?? []).map((line) => ({ line, formulas: lineFormulas(line) })).filter((l) => l.formulas.length > 0);
    if (lines.length === 0) {
      if (el.level === 'text') continue;
      return null;
    }
    const { x, y } = sel.point;
    const dy = (l: VDTLine) => (y < l.bbox.y ? l.bbox.y - y : y > l.bbox.y + l.bbox.height ? y - l.bbox.y - l.bbox.height : 0);
    const near = lines.reduce((a, b) => (dy(b.line) < dy(a.line) ? b : a));
    const dx = (f: { x: number; width: number }) => (x < f.x ? f.x - x : x > f.x + f.width ? x - f.x - f.width : 0);
    const hit = near.formulas.reduce((a, b) => (dx(b) < dx(a) ? b : a));
    return { tex: hit.tex, display: false };
  }
  return null;
}
