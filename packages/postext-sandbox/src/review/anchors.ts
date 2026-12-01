// A suggestion's anchor in its chapter's Markdown (see ../server/client):
// made from a selection, found again in a text that has changed since,
// and the change that applies the suggestion. As the server does it, so
// both find the same place: first where the anchor says, with the same
// text on each side; else the one place in the chapter where the text
// before, the text itself and the text after appear together — never a
// guess between two. Offsets are UTF-16 code units, as JavaScript counts.

import type { TextChange } from '../book/textChanges.js';
import type { Suggestion, SuggestionAnchor, SuggestionKind } from '../server/client.js';

/** The context kept on each side of an anchor (the server's limit). */
export const ANCHOR_CONTEXT = 32;

const isHigh = (code: number) => code >= 0xd800 && code <= 0xdbff;
const isLow = (code: number) => code >= 0xdc00 && code <= 0xdfff;

/** The anchor of `[start, end)` of `markdown`: up to 32 code units on each
 *  side, never half a surrogate pair. */
export function makeAnchor(markdown: string, start: number, end: number): SuggestionAnchor {
  const from = Math.max(0, Math.min(start, end, markdown.length));
  const to = Math.min(markdown.length, Math.max(start, end, 0));
  let a = Math.max(0, from - ANCHOR_CONTEXT);
  if (a > 0 && isLow(markdown.charCodeAt(a))) a++;
  let b = Math.min(markdown.length, to + ANCHOR_CONTEXT);
  if (b < markdown.length && isHigh(markdown.charCodeAt(b - 1))) b--;
  return { inicio: from, fin: to, antes: markdown.slice(a, from), texto: markdown.slice(from, to), despues: markdown.slice(to, b) };
}

/** Whether the anchor's text is still at `[start, end)` with its context
 *  on each side. */
export function anchorAt(markdown: string, anchor: SuggestionAnchor, start = anchor.inicio, end = anchor.fin): boolean {
  return start >= 0 && start <= end && end <= markdown.length
    && markdown.slice(start, end) === anchor.texto
    && markdown.slice(0, start).endsWith(anchor.antes)
    && markdown.slice(end).startsWith(anchor.despues);
}

/** The one place in `markdown` where the anchor's context and text
 *  appear together, or null. */
function findOnce(markdown: string, anchor: SuggestionAnchor): { start: number; end: number } | null {
  const needle = anchor.antes + anchor.texto + anchor.despues;
  if (!needle) return null;
  const first = markdown.indexOf(needle);
  if (first < 0 || markdown.indexOf(needle, first + 1) >= 0) return null;
  const start = first + anchor.antes.length;
  return { start, end: start + anchor.texto.length };
}

/** Where the anchor's text is in `markdown` now: where `moved` (the anchor
 *  carried past changes accepted here, see {@link shiftRange}) says, at
 *  `hint` (where the server found it in a later revision) or where it was
 *  made, with its context; else the one place the context and the text
 *  appear together. Null when they appear nowhere or more than once
 *  (overlaps counted). */
export function locateAnchor(
  markdown: string,
  anchor: SuggestionAnchor,
  hint?: { inicio: number; fin: number } | null,
  moved?: SuggestionAnchor | null,
): { start: number; end: number } | null {
  if (moved && anchorAt(markdown, moved)) return { start: moved.inicio, end: moved.fin };
  if (hint && anchorAt(markdown, anchor, hint.inicio, hint.fin)) return { start: hint.inicio, end: hint.fin };
  if (anchorAt(markdown, anchor)) return { start: anchor.inicio, end: anchor.fin };
  return findOnce(markdown, anchor) ?? (moved ? findOnce(markdown, moved) : null);
}

/** Where `range` of a text is after `changes` (made on that text, none
 *  overlapping another): moved by what they changed before it. Null when
 *  one touches it: its text is not what it was. An insertion where an
 *  insertion goes is after it. */
export function shiftRange(range: { start: number; end: number }, changes: readonly TextChange[]): { start: number; end: number } | null {
  let delta = 0;
  for (const c of changes) {
    const sameCaret = c.from === c.to && range.start === range.end && c.from === range.start;
    if (c.to <= range.start && !sameCaret) delta += c.insert.length - (c.to - c.from);
    else if (c.from < range.end) return null;
  }
  return { start: range.start + delta, end: range.end + delta };
}

/** The anchor made again in `markdown` at `range`, where its text moved:
 *  the same text with the context it has there now; null when the text
 *  there is not its own. */
export function reanchor(markdown: string, anchor: SuggestionAnchor, range: { start: number; end: number }): SuggestionAnchor | null {
  if (markdown.slice(range.start, range.end) !== anchor.texto) return null;
  return makeAnchor(markdown, range.start, range.end);
}

/** What a kind of suggestion does to the text: `[start, end)` becomes
 *  `nuevo` (a replacement, or an insertion at an empty range), is taken
 *  out (a deletion), or stays (a comment). */
export function replacementOf(kind: SuggestionKind, nuevo: string): string | null {
  if (kind === 'comentario') return null;
  return kind === 'supresion' ? '' : nuevo;
}

/** A suggestion as the review applies it. */
export type ApplicableSuggestion = Pick<Suggestion, 'id' | 'tipo' | 'nuevo' | 'ancla' | 'anclaEnRevision' | 'ajustada'>;

/** The change that applies `s` to `markdown`; `none` for a comment, which
 *  changes nothing; null when its text is not found (unanchored). */
export function suggestionChange(markdown: string, s: ApplicableSuggestion): TextChange | 'none' | null {
  const insert = replacementOf(s.tipo, s.nuevo);
  if (insert === null) return 'none';
  const at = locateAnchor(markdown, s.ancla, s.anclaEnRevision, s.ajustada);
  if (!at) return null;
  return { from: at.start, to: at.end, insert, expect: markdown.slice(at.start, at.end) };
}

export interface AppliedSuggestions {
  /** The text with every suggestion that could be applied. */
  text: string;
  /** The changes made, against the text given (non-overlapping). */
  changes: TextChange[];
  /** The suggestions applied, comments among them, in the order given. */
  applied: string[];
  /** The ones left out: not found, or touching text another one changes. */
  skipped: { id: string; reason: 'unanchored' | 'overlap' }[];
}

/**
 * Apply several suggestions of one chapter at once: each found in the text
 * as given, in order; one whose text another one already changes (or that
 * inserts where another one replaces) is left out rather than applied to
 * the wrong characters.
 */
export function applySuggestions(markdown: string, list: readonly ApplicableSuggestion[]): AppliedSuggestions {
  const changes: TextChange[] = [];
  const applied: string[] = [];
  const skipped: AppliedSuggestions['skipped'] = [];
  const clash = (c: TextChange) => changes.some((o) => (c.from < o.to && o.from < c.to) || (c.from === o.from && (c.from === c.to || o.from === o.to)) || (c.from === c.to && c.from > o.from && c.from < o.to) || (o.from === o.to && o.from > c.from && o.from < c.to));
  for (const s of list) {
    const change = suggestionChange(markdown, s);
    if (change === 'none') {
      applied.push(s.id);
      continue;
    }
    if (change === null) {
      skipped.push({ id: s.id, reason: 'unanchored' });
      continue;
    }
    if (clash(change)) {
      skipped.push({ id: s.id, reason: 'overlap' });
      continue;
    }
    changes.push(change);
    applied.push(s.id);
  }
  const sorted = [...changes].sort((a, b) => b.from - a.from || b.to - a.to);
  let text = markdown;
  for (const c of sorted) text = text.slice(0, c.from) + c.insert + text.slice(c.to);
  return { text, changes: sorted, applied, skipped };
}
