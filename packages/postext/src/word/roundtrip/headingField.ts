// An opener can have several bookmarks with one block id. The original
// heading grammar decides which boxes share a field, including cases
// where the title and two attributes have the same visible value.
import { HEADING_ATTRS_RE, headingAttrTokens } from '../../parse/attrs.js';
import { headingIsHidden } from '../../pipeline/sections/headingStyles.js';
import type { MapFragment } from '../anchors/types.js';
import type { BlockView } from './blocks.js';
import type { SourceEdit } from './edits.js';

export interface HeadingField {
  start: number;
  end: number;
  title?: true;
  hidden?: true;
  marker?: number;
  protected?: boolean;
  delimiter?: string;
}

export function headingFields() {
  let chapter = -1;
  let from = 0;
  let to = 0;
  let fields: HeadingField[] = [];
  return (f: Pick<MapFragment, 'range' | 'target'>, base: string): HeadingField | undefined => {
    const [a, b] = f.range;
    if (f.target.kind !== 'markdown' || a < 0 || a > b || b > base.length) return;
    if (f.target.chapter !== chapter || a < from || a >= to) {
      chapter = f.target.chapter;
      from = a > 0 ? base.lastIndexOf('\n', a - 1) + 1 : 0;
      const nl = base.indexOf('\n', a);
      to = nl < 0 ? base.length : nl;
      fields = [];
      const line = base.slice(from, to);
      const open = line.lastIndexOf('{');
      if (open < 1) return;
      // Only the two units before the opening brace can affect CJK glue.
      const m = HEADING_ATTRS_RE.exec(line.slice(Math.max(0, open - 2)));
      const tokens = m && headingAttrTokens(m[1]!, m[0][0] !== '{');
      if (!tokens) return;
      const blob = from + open + 1;
      const title: HeadingField = { start: from, end: blob - 1, title: true };
      fields.push(title);
      for (const token of tokens) {
        if (token.key === 'hidden' && headingIsHidden({ attrs: { hidden: token.value } }, undefined)) title.hidden = true;
        const start = blob + (token.valueStart ?? token.start);
        fields.push({
          marker: blob + token.start,
          start, end: blob + (token.valueEnd ?? token.end),
          protected: token.flag || m[1]![token.start] === '#',
          ...(token.quoted ? { delimiter: base[start - 1]! } : {}),
        });
      }
    }
    return fields.find((field) => field.start <= a && b <= field.end);
  };
}

/** A physical line break or brace ends the attribute blob in the
 *  Markdown grammar. Keep the whole value in that case. */
export function safeHeadingEdits(field: HeadingField, edits: readonly SourceEdit[]): boolean {
  let length = field.end - field.start;
  for (const e of edits) {
    if (e.reject) continue;
    if (field.protected || e.start < field.start || e.end > field.end || /[{}\r\n\u2028\u2029]/.test(e.text)) return false;
    const q = field.delimiter;
    if (q ? e.text.includes(q === '“' ? '”' : q === '「' ? '」' : q) : /[\s'"“「]/.test(e.text)) return false;
    length += e.text.length - (e.end - e.start);
  }
  return length > 0 || field.delimiter !== undefined;
}

/** Distinct logical blocks can print one source value. Equal changed
 *  copies propose one edit. Different readings must never be merged hunk
 *  by hunk, even when their individual hunks do not overlap. */
export function headingCopies(blocks: readonly BlockView[], skipped: ReadonlySet<BlockView>): Map<BlockView, 'repeat' | 'conflict'> {
  const groups = new Map<string, Map<string, BlockView>>();
  const decisions = new Map<BlockView, 'repeat' | 'conflict'>();
  for (const v of blocks) {
    if (v.field?.marker === undefined || v.target.kind !== 'markdown' || v.missing || skipped.has(v) ||
        v.O === v.N || !v.frags.every(f => f.role?.startsWith('attr:heading:'))) continue;
    // Manual line breaks create separate source ranges in one field.
    const key = [v.target.chapter, ...v.range].join('/');
    let group = groups.get(key);
    if (!group) groups.set(key, (group = new Map()));
    if (group.has(v.N)) decisions.set(v, 'repeat');
    else group.set(v.N, v);
  }
  for (const group of groups.values()) {
    if (group.size > 1) for (const v of group.values()) decisions.set(v, 'conflict');
  }
  return decisions;
}
