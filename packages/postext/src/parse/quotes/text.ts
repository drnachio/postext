// Straight quotation marks set as the language's pairs (#1965,
// `typography.quotes`): `"…"` becomes the primary pair, `'…'` the secondary
// one, and an apostrophe `’`. Applied to the text as it is read, so every
// output prints the same characters.
import type { InlineSpan } from '../types.js';
import type { ResolvedQuotePairs } from '../../types/text/typography.js';
import { quotePairsInPassage } from '../../defaults/text/typography.js';
import { languageOf } from '../../hyphenation/locale.js';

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

/** Words a language opens with an apostrophe for letters left out
 *  (#2012): `'tis`, `rock 'n' roll`, Dutch `'s avonds`, German `so 'n`.
 *  Such an apostrophe is `’`, never an opening `‘`. Lower case, without
 *  the apostrophe. */
const ELISIONS: Readonly<Record<string, ReadonlySet<string>>> = {
  en: new Set(['tis', 'twas', 'twere', 'twill', 'twould', 'em', 'n', 'til', 'cause', 'bout', 'nuff', 'gainst', 'neath', 'twixt', 'round', 'cept', 'fore', 'scuse', 'cos']),
  nl: new Set(['s', 't', 'n', 'k', 'm']),
  de: new Set(['s', 'n', 'ne', 'nen', 'nem', 'ner', 'nes', 'm']),
  af: new Set(['n', 's']),
};

/** The elisions of every language, for a text whose language is unknown
 *  (pairs a book names). */
const ANY_ELISION: ReadonlySet<string> = new Set(Object.values(ELISIONS).flatMap((words) => [...words]));

const WORD_CHAR = /[\p{L}\p{M}]/u;

/** Whether the apostrophe at `i` opens a word `lang` shortens. */
function opensElision(text: string, i: number, lang: string | undefined): boolean {
  let end = i + 1;
  while (end < text.length && WORD_CHAR.test(text[end]!)) end++;
  if (end === i + 1) return false;
  const words = lang === undefined ? ANY_ELISION : ELISIONS[languageOf(lang)];
  return words !== undefined && words.has(text.slice(i + 1, end).toLowerCase());
}

/** Where a text's quotes take their pairs from, character by character
 *  (#2012): `langAt(i)`, the language of the passage the character at `i`
 *  is in (`undefined`: the text's own). */
export interface QuoteLanguages {
  langAt: (i: number) => string | undefined;
}

/**
 * `text` with its straight quotation marks set as `pairs`, or `undefined`
 * when it has none to set. `skip(i)` keeps the character at `i` as it is
 * (inline code). An apostrophe between two letters or digits, before a
 * digit (`'90s`), opening a word the language shortens (`'tis`, `'n'`), or
 * one that closes nothing (`dogs'`) is `’`; a `"` with a space on both
 * sides is left as typed (inches, ditto marks). Inside the primary pair a
 * space the author typed becomes `spaceInside`'s; when there is none, one
 * is set. With `languages`, under `'auto'`, a passage in another language
 * opens its quotes with that language's pairs, and a quote closes with the
 * pair it opened with, whatever language the text has switched to since
 * (#2012).
 */
export function smartQuoteText(text: string, pairs: ResolvedQuotePairs, skip?: (i: number) => boolean, languages?: QuoteLanguages): QuoteEdit | undefined {
  if (!text.includes('"') && !text.includes("'")) return undefined;
  let out = '';
  const from: number[] = [];
  const push = (s: string, at: number): void => {
    out += s;
    for (let k = 0; k < s.length; k++) from.push(at);
  };
  const doubles: ResolvedQuotePairs[] = [];
  const singles: ResolvedQuotePairs[] = [];
  let openedAt = -2;
  let changed = false;
  for (let i = 0; i < text.length; i++) {
    const ch = text[i]!;
    if ((ch !== '"' && ch !== "'") || skip?.(i)) {
      push(ch, i);
      continue;
    }
    const lang = languages?.langAt(i);
    // A passage in a language with no pairs keeps what it opens as typed.
    const here = lang === undefined ? pairs : quotePairsInPassage(pairs, lang);
    const open = ch === '"' ? doubles : singles;
    if (!here && open.length === 0) {
      push(ch, i);
      continue;
    }
    const top = open[open.length - 1];
    const space = here ? SPACE_INSIDE[here.spaceInside] : '';
    const closeSpace = SPACE_INSIDE[(top ?? here ?? pairs).spaceInside];
    const prev = i > 0 ? text[i - 1] : undefined;
    const next = text[i + 1];
    const afterSpace = prev === undefined || isSpace(prev) || OPEN_CONTEXT.has(prev) || openedAt === i - 1;
    // `" texte "`: French typed with its spaces, the mark between two.
    const spaced = ch === '"' && space !== '' && doubles.length === 0 && next === ' ' && text[i + 2] !== undefined && !isSpace(text[i + 2]);
    // …and `texte "` closes the pair it opened; `"mot` opens one inside.
    const spacedClose = ch === '"' && closeSpace !== '' && doubles.length > 0 && isSpace(prev) && (next === undefined || !LETTER_OR_DIGIT.test(next));
    const opening = here !== undefined && afterSpace && !spacedClose && next !== undefined && (!isSpace(next) || spaced);
    changed = true;
    if (ch === "'") {
      if (prev !== undefined && LETTER_OR_DIGIT.test(prev) && next !== undefined && LETTER_OR_DIGIT.test(next)) {
        push(here ? '\u{2019}' : ch, i);
      } else if (opening && !DIGIT.test(next!) && !opensElision(text, i, lang ?? pairs.language)) {
        push(here!.secondary[0], i);
        singles.push(here!);
        openedAt = i;
      } else if (!opening && top) {
        push(top.secondary[1], i);
        singles.pop();
      } else {
        push(here ? '\u{2019}' : ch, i);
      }
      continue;
    }
    if (opening) {
      push(here!.primary[0], i);
      doubles.push(here!);
      openedAt = i;
      if (space) {
        // A space typed after the mark becomes the pair's.
        if (next === ' ') push(space, ++i);
        else push(space, i);
      }
    } else if (prev !== undefined && (!isSpace(prev) || doubles.length > 0) && (top ?? here)) {
      const close = (top ?? here)!;
      if (closeSpace) {
        if (out.endsWith(' ')) out = out.slice(0, -1) + closeSpace;
        else push(closeSpace, i);
      }
      push(close.primary[1], i);
      doubles.pop();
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

/** The language a span's isolate names (`:ltr[…]{lang=en}`), the
 *  innermost that names one, as the hyphenation reads it (#1547). */
function isolateLanguage(span: InlineSpan): string | undefined {
  for (let d = span.direction; d; d = d.outer) if (d.lang !== undefined) return d.lang;
  return undefined;
}

/**
 * `spans` with their straight quotes set as `pairs` (see
 * {@link smartQuoteText}), the ranges riding on them (links, highlight
 * marks, struck and underlined text) moved with their characters, or
 * `undefined` when nothing changes. `skip(i)` names the characters of the
 * joined text left as they are; `lang`, the language of the block they
 * are in when it names one (#2012).
 */
export function smartQuoteSpans(spans: readonly InlineSpan[], pairs: ResolvedQuotePairs, skip?: (i: number) => boolean, lang?: string): { spans: InlineSpan[]; from: number[] } | undefined {
  const text = spans.map((s) => s.text).join('');
  if (!text.includes('"') && !text.includes("'")) return undefined;
  const kept: boolean[] = [];
  const langs: Array<string | undefined> = [];
  let named = lang !== undefined;
  for (const s of spans) {
    const keep = keepsItsText(s);
    const own = isolateLanguage(s) ?? lang;
    if (own !== undefined) named = true;
    for (let k = 0; k < s.text.length; k++) {
      kept.push(keep);
      langs.push(own);
    }
  }
  const edit = smartQuoteText(text, pairs, (i) => kept[i] === true || skip?.(i) === true, named ? { langAt: (i) => langs[i] } : undefined);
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
