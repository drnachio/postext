// The old facsimile names the resource even when the chapter supplies
// the words. An in-range position in the catalog proves no ownership.
import type { ExportMap } from '../anchors/types.js';
import { closingBracket } from '../../parse/blockParser.js';
import { extractFrontmatter } from '../../parse/frontmatter.js';
import { parseMarkdownWithIssues } from '../../parse/index.js';
import { figureSources, wordSource } from '../figureWords.js';
import { safeHeadingEdits } from './headingField.js';
import type { PlacedEdit } from './merge.js';
import type { BlockView } from './blocks.js';

export function protectedFigures(map: ExportMap, source: (chapter: number) => string | undefined) {
  const owners = new Map<string, Set<number>>();
  const missing = new Set<number>();
  if (map.fragments.some(f => f.target.kind === 'resource' &&
      (f.target.field === 'caption' || f.target.field === 'note'))) {
    for (let i = 0; i < map.chapters.length; i++) {
      const markdown = source(i);
      if (markdown === undefined) {
        missing.add(i);
        continue;
      }
      for (const [id, words] of figureSources(markdown)) {
        for (const field of ['caption', 'note'] as const) {
          if (!words[field]) continue;
          const key = field + ':' + id;
          let group = owners.get(key);
          if (!group) owners.set(key, (group = new Set()));
          group.add(i);
        }
      }
    }
  }
  return (v: BlockView): boolean => {
    const t = v.target;
    if (t.kind !== 'resource' || (t.field !== 'caption' && t.field !== 'note')) return false;
    const known = owners.get(t.field + ':' + t.resourceId);
    return v.frags.some(f => {
      const c = f.figureChapter;
      return c === undefined ? !!known || !!missing.size :
        !Number.isInteger(c) || !map.chapters[c] || missing.has(c) || known?.has(c);
    });
  };
}


/** A mapped resource word has its own grammar even when it looks like
 *  ordinary body text. Keep equal words in two declarations separate. */
export interface FigureField {
  id: string;
  role: 'caption' | 'note';
  start: number;
  end: number;
  line: boolean;
  delimiter?: string;
}

/** Parse only chapters with mapped figure words. The same index can
 *  serve multiple occurrences, including repeats on another page. */
export function figureFields() {
  let previous: string | undefined;
  let fields: FigureField[] = [];
  return (md: string, role: string | undefined, at: [number, number]): FigureField | undefined => {
    if (role !== 'caption' && role !== 'note') return;
    if (md !== previous) {
      previous = md;
      fields = [];
      const offset = extractFrontmatter(md).contentOffset;
      for (const b of parseMarkdownWithIssues(md.slice(offset)).blocks) {
        if (!b.resourceId || !b.figure?.words) continue;
        for (const name of ['caption', 'note'] as const) {
          const word = b.figure.words[name];
          if (!word) continue;
          const { start } = wordSource(md, offset, word);
          if (start < 0) continue;
          const prev = md[start - 1] ?? '';
          fields.push({ start, end: start + word.text.length, id: b.resourceId, role: name,
            line: prev === '[', ...(/^["'“「]$/.test(prev) ? { delimiter: prev } : {}) });
        }
      }
      fields.sort((a, b) => a.start - b.start);
    }
    let lo = 0, hi = fields.length;
    while (lo < hi) {
      const i = (lo + hi) >>> 1;
      if (fields[i]!.end < at[0]) lo = i + 1;
      else hi = i;
    }
    const f = fields[lo];
    return f && f.role === role && f.start <= at[0] && at[1] <= f.end ? f : undefined;
  };
}

export function sameFigure(before: FigureField, after: FigureField | undefined): boolean {
  return !!after && before.role === after.role && before.id === after.id &&
    before.line === after.line && before.delimiter === after.delimiter;
}

/** Inspect the entire value that would be written. A balanced-looking
 *  pair in a hunk can still close the outer word too early. */
export function checkFigureEdits(base: string, field: FigureField, edits: PlacedEdit[]): void {
  if (!edits.length) return;
  let text = base.slice(field.start, field.end);
  let edge = field.end;
  // Same order as the merge, including two insertions at one boundary.
  let safe = true;
  for (const e of edits) {
    if (e.start < field.start || e.end > edge || /[\r\n\u2028\u2029]/.test(e.edit.text)) {
      safe = false;
      break;
    }
    text = text.slice(0, e.start - field.start) + e.edit.text + text.slice(e.end - field.start);
    edge = e.start;
  }
  safe &&= field.line ? closingBracket(text + ']', 0) === text.length :
    safeHeadingEdits(field, edits.map(e => ({ ...e.edit, start: e.start, end: e.end })));
  if (safe) return;
  for (const e of edits) {
    e.status = 'rejected';
    e.reason = 'figure-syntax';
  }
}
