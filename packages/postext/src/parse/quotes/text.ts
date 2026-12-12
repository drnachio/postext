// Straight quotation marks set as the language's pairs (#1965,
// `typography.quotes`): `"…"` becomes the primary pair, `'…'` the secondary
// one, and an apostrophe `’`. Applied to the text as it is read, so every
// output prints the same characters.
import type { InlineSpan } from '../types.js';
import type { ResolvedQuotePairs } from '../../types/text/typography.js';

const SPACE_INSIDE: Readonly<Record<ResolvedQuotePairs['spaceInside'], string>> = { none: '', thin: '\u{202F}', nbsp: '\u{00A0}' };

/** What may stand right before an opening quotation mark besides a space:
 *  an opening bracket, a dash, a slash, or an opening mark. */
const OPEN_CONTEXT = new Set(['(', '[', '{', '\u{2014}', '\u{2013}', '-', '/', '«', '‹', '„', '‚', '“', '‘', '「', '『', '¿', '¡']);
const LETTER_OR_DIGIT = /[\p{L}\p{N}\p{M}]/u;
const DIGIT = /\p{N}/u;

/** A space, a no-break space, a line or paragraph separator (a forced
 *  break). */
function isSpace(ch: string | undefined): boolean {
  return ch !== undefined && /[\s\u{00A0}\u{202F}\u{2028}\u{2029}]/u.test(ch);
}

/** A text with its quotes set, and where each of its characters comes from
 *  in the text before: `from[j]` is the offset of the character `text[j]`
 *  stands for (a space set inside a pair stands for its mark, or for the
 *  space it replaces). Never decreasing. */
export interface QuoteEdit {
  text: string;
  from: number[];
}

/**
 * `text` with its straight quotation marks set as `pairs`, or `undefined`
 * when it has none to set. `skip(i)` keeps the character at `i` as it is
 * (inline code). An apostrophe between two letters or digits, or one that
 * closes nothing (`dogs'`, `'90s`), is `’`; a `"` with a space on both
 * sides is left as typed (inches, ditto marks). Inside the primary pair a
 * space the author typed becomes `spaceInside`'s; when there is none, one
 * is set.
 */
export function smartQuoteText(text: string, pairs: ResolvedQuotePairs, skip?: (i: number) => boolean): QuoteEdit | undefined {
  if (!text.includes('"') && !text.includes("'")) return undefined;
  const space = SPACE_INSIDE[pairs.spaceInside];
  let out = '';
  const from: number[] = [];
  const push = (s: string, at: number): void => {
    out += s;
    for (let k = 0; k < s.length; k++) from.push(at);
  };
  let openDouble = 0;
  let openSingle = 0;
  let openedAt = -2;
  let changed = false;
  for (let i = 0; i < text.length; i++) {
    const ch = text[i]!;
    if ((ch !== '"' && ch !== "'") || skip?.(i)) {
      push(ch, i);
      continue;
    }
    const prev = i > 0 ? text[i - 1] : undefined;
    const next = text[i + 1];
    const afterSpace = prev === undefined || isSpace(prev) || OPEN_CONTEXT.has(prev) || openedAt === i - 1;
    // `" texte "`: French typed with its spaces, the mark between two.
    const spaced = ch === '"' && space !== '' && openDouble === 0 && next === ' ' && text[i + 2] !== undefined && !isSpace(text[i + 2]);
    // …and `texte "` closes the pair it opened.
    const spacedClose = ch === '"' && space !== '' && openDouble > 0 && isSpace(prev);
    const opening = afterSpace && !spacedClose && next !== undefined && (!isSpace(next) || spaced);
    changed = true;
    if (ch === "'") {
      if (prev !== undefined && LETTER_OR_DIGIT.test(prev) && next !== undefined && LETTER_OR_DIGIT.test(next)) {
        push('\u{2019}', i);
      } else if (opening && !DIGIT.test(next!)) {
        push(pairs.secondary[0], i);
        openSingle++;
        openedAt = i;
      } else if (!opening && openSingle > 0) {
        push(pairs.secondary[1], i);
        openSingle--;
      } else {
        push('\u{2019}', i);
      }
      continue;
    }
    if (opening) {
      push(pairs.primary[0], i);
      openDouble++;
      openedAt = i;
      if (space) {
        // A space typed after the mark becomes the pair's.
        if (next === ' ') push(space, ++i);
        else push(space, i);
      }
    } else if (prev !== undefined && (!isSpace(prev) || openDouble > 0)) {
      if (space) {
        if (out.endsWith(' ')) out = out.slice(0, -1) + space;
        else push(space, i);
      }
      push(pairs.primary[1], i);
      openDouble = Math.max(0, openDouble - 1);
    } else {
      push(ch, i);
    }
  }
  return changed && out !== text ? { text: out, from } : undefined;
}

/** `firstAt[k]`: the first offset `j` of the new text with `from[j] >= k`,
 *  for `k` from 0 to `length` (the new text's length past the end). */
function firstAtOf(from: readonly number[], length: number): number[] {
  const firstAt = new Array<number>(length + 1);
  let j = 0;
  for (let k = 0; k <= length; k++) {
    while (j < from.length && from[j]! < k) j++;
    firstAt[k] = j;
  }
  return firstAt;
}

/** Spans whose text is no prose: an address set as text, or a placeholder
 *  that stands for markup (a formula, a chip, a reference…). */
function keepsItsText(span: InlineSpan): boolean {
  return span.url === true || span.math !== undefined || span.mathRender !== undefined || span.chip !== undefined
    || span.citation !== undefined || span.footnote !== undefined || span.ref !== undefined || span.swatch !== undefined;
}

/**
 * `spans` with their straight quotes set as `pairs` (see
 * {@link smartQuoteText}), the ranges riding on them (links, highlight
 * marks, struck and underlined text) moved with their characters, or
 * `undefined` when nothing changes. `skip(i)` names the characters of the
 * joined text left as they are.
 */
export function smartQuoteSpans(spans: readonly InlineSpan[], pairs: ResolvedQuotePairs, skip?: (i: number) => boolean): { spans: InlineSpan[]; from: number[] } | undefined {
  const text = spans.map((s) => s.text).join('');
  if (!text.includes('"') && !text.includes("'")) return undefined;
  const kept: boolean[] = [];
  for (const s of spans) {
    const keep = keepsItsText(s);
    for (let k = 0; k < s.text.length; k++) kept.push(keep);
  }
  const edit = smartQuoteText(text, pairs, (i) => kept[i] === true || skip?.(i) === true);
  if (!edit) return undefined;
  const firstAt = firstAtOf(edit.from, text.length);
  const out: InlineSpan[] = [];
  let a = 0;
  for (const s of spans) {
    const b = a + s.text.length;
    const start = firstAt[a]!;
    const next = edit.text.slice(start, firstAt[b]!);
    if (next === s.text) {
      out.push(s);
    } else {
      const moved: InlineSpan = { ...s, text: next };
      if (s.links) moved.links = s.links.map((l) => ({ ...l, start: firstAt[a + l.start]! - start, end: firstAt[a + l.end]! - start }));
      out.push(moved);
    }
    a = b;
  }
  return { spans: out, from: edit.from };
}

/** `map` (one entry per character of the text before) read through
 *  `from`: one entry per character of the new text. */
export function remapThrough(map: readonly number[], from: readonly number[]): number[] {
  return from.map((k) => map[k] ?? map[map.length - 1] ?? 0);
}
