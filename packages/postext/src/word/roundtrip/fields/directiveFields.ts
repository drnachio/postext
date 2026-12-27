// Validate the exact container or figure property before granting a
// writable range. The same index serves all fragments of one chapter.
import { closingBracket } from '../../../parse/blockParser.js';
import { extractFrontmatter } from '../../../parse/frontmatter.js';
import { parseMarkdownWithIssues } from '../../../parse/index.js';
import { uppercasePreservingLength } from '../../../pipeline/text/greekCaps.js';
import { wordSource } from '../../figureWords.js';
import { safeHeadingEdits } from './headingField.js';
import type { PlacedEdit } from '../merge.js';

export interface DirectiveField {
  kind: 'figure' | 'callout';
  id?: string;
  type?: string;
  role: 'caption' | 'note' | 'title' | 'label';
  start: number;
  end: number;
  line: boolean;
  delimiter?: string;
}

export function directiveProperty(role: string | undefined): DirectiveField['role'] | undefined {
  switch (role) {
    case 'caption':
    case 'note':
      return role;
    case 'callout':
    case 'attr:callout:title':
      return 'title';
    case 'attr:callout:label':
      return 'label';
  }
}

function collect(md: string) {
  const offset = extractFrontmatter(md).contentOffset;
  const fields: DirectiveField[] = [];
  const callouts: [number, number][] = [];
  const runInStarts = new Set<number>();
  let depth = 0, start = 0;
  function add(owner: Pick<DirectiveField, 'kind' | 'id' | 'type'>, role: DirectiveField['role'], start: number, end: number) {
    if (start <= 0 || end < start || end > md.length) return;
    const prev = md[start - 1]!;
    fields.push({ ...owner, start, end, role, line: owner.kind === 'figure' && prev === '[',
      ...(/^["'“「]$/.test(prev) ? { delimiter: prev } : {}) });
  }
  for (const b of parseMarkdownWithIssues(md.slice(offset)).blocks) {
    if (b.type === 'containerEnd' && b.containerName === 'callout' && depth > 0) {
      depth--;
      if (depth === 0) callouts.push([start, offset + b.sourceEnd]);
    }
    if (b.type === 'containerStart' && b.containerName === 'callout') {
      if (!depth) start = offset + b.sourceEnd;
      depth++;
      const attrs = b.containerAttrs;
      for (const name of ['title', 'label'] as const) {
        const range = b.containerAttrSources?.[name];
        if (!range) continue;
        const start = offset + range.sourceStart;
        const end = offset + range.sourceEnd;
        if (md.slice(start, end) !== attrs?.[name]) continue;
        add({ kind: 'callout', id: attrs.id, type: attrs.type }, name, start, end);
      }
    }
    if (depth && (b.type === 'paragraph' || b.type === 'blockquote') && b.sourceMap.length) {
      runInStarts.add(offset + b.sourceMap[0]!);
    }
    if (!b.resourceId || !b.figure?.words) continue;
    for (const name of ['caption', 'note'] as const) {
      const word = b.figure.words[name];
      if (!word) continue;
      const { start } = wordSource(md, offset, word);
      add({ kind: 'figure', id: b.resourceId }, name, start, start + word.text.length);
    }
  }
  return { fields: fields.sort((a, b) => a.start - b.start), callouts, runInStarts };
}

export function directiveFields() {
  let previous: string | undefined;
  let data: ReturnType<typeof collect> | undefined;
  function index(md: string) {
    if (md !== previous || !data) {
      previous = md;
      data = collect(md);
    }
    return data;
  }
  function insideCallout(md: string, [start, end]: [number, number]) {
    const { callouts, runInStarts } = index(md);
    let lo = 0, hi = callouts.length;
    while (lo < hi) {
      const i = (lo + hi) >>> 1;
      if (callouts[i]![1] <= start) lo = i + 1;
      else hi = i;
    }
    const box = callouts[lo];
    if (!box || start < box[0] || end > box[1]) return;
    return runInStarts;
  }
  function atRange(md: string, role: DirectiveField['role'], at: [number, number]): DirectiveField | undefined {
    const { fields } = index(md);
    let lo = 0, hi = fields.length;
    while (lo < hi) {
      const i = (lo + hi) >>> 1;
      if (fields[i]!.end < at[0]) lo = i + 1;
      else hi = i;
    }
    const f = fields[lo];
    return f && f.role === role && f.start <= at[0] && at[1] <= f.end ? f : undefined;
  }
  return { atRange, insideCallout };
}

/** Verify the complete fixed projection, including the addresses of
 *  characters whose capital form would expand. Only soft line breaks
 *  added between printed lines are allowed to have no source. */
export function fixedTitle(base: string, field: DirectiveField, shown: string, map: number[]): 'literal' | 'capitals' | undefined {
  if (field.kind !== 'callout' || field.role !== 'title' || shown.length !== map.length) return;
  let last = field.start - 1;
  let literal = true;
  let complete = true;
  let visible = '';
  for (let i = 0; i < shown.length; i++) {
    const at = map[i]!;
    if (at === -1 && shown[i] === '\n') continue;
    if (at <= last || at >= field.end) return;
    if (at !== last + 1) complete = false;
    last = at;
    if (shown[i] !== base[at] && !(/\s/u.test(shown[i]!) && /\s/u.test(base[at]!))) literal = false;
    visible += shown[i]!;
  }
  if (literal) return 'literal';
  if (complete && last + 1 === field.end && uppercasePreservingLength(base.slice(field.start, field.end)) === visible) return 'capitals';
}

export function sameDirective(before: DirectiveField, after: DirectiveField | undefined): boolean {
  return !!after && before.kind === after.kind && before.type === after.type && before.role === after.role && before.id === after.id &&
    before.line === after.line && before.delimiter === after.delimiter;
}

/** Inspect the entire value that would be written. A balanced-looking
 *  pair in a hunk can still close the outer word too early. */
export function checkDirectiveEdits(base: string, field: DirectiveField, edits: PlacedEdit[]): void {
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
    e.reason = field.kind === 'figure' ? 'figure-syntax' : 'callout-syntax';
  }
}
