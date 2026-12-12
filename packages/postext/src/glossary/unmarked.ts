// Words of an entry written out where a use was meant (#1991): an
// abbreviation's short form or a term set in plain text, which loses the
// first use's long form and the page in the list. Read from the source
// alone, outside code, maths, headings, links, uses, `:::terms` blocks and
// directive lines; off unless `glossary.checks.unmarkedUse` is on.
//
// An abbreviation's short form matches as written (`PDF/UA`, its plural
// `PDF/UAs`); a term matches with any case on the first letter of each of
// its words (`Kerning` at a sentence's start), and in its plural. A match
// stands as a whole word: no letter, digit or `_` touches it. Chinese,
// Japanese and Korean set no spaces: their letters do not join a word, and
// a form of theirs needs no boundary.

import type { GlossaryEntry } from '../types/structure/glossary.js';
import { entryKind } from './entries.js';
import { stripInlineFormatting } from '../parse/inlineFormatting/parse.js';

/** One place the text writes an entry's words out: the entry, the words
 *  as found and where they are in the text read. */
export interface UnmarkedUse {
  id: string;
  text: string;
  sourceStart: number;
  sourceEnd: number;
}

interface Form {
  id: string;
  /** The form as an anchored test, to tell which entry a match is. */
  test: RegExp;
  pattern: string;
  length: number;
}

const escape = (s: string): string => s.replace(/[.*+?^${}()|[\]\\/]/g, '\\$&');
const CJK_CLASS = '[\\p{Script=Han}\\p{Script=Hiragana}\\p{Script=Katakana}\\p{Script=Hangul}]';
const CJK = new RegExp(CJK_CLASS, 'u');
/** A letter, digit or `_` that joins a word: Chinese, Japanese and Korean
 *  letters set no spaces, so they bound a word of another script. */
const WORD = `(?:(?!${CJK_CLASS})[\\p{L}\\p{N}_])`;

/** The words an entry is checked by. */
function wordsOf(entry: GlossaryEntry): { words: string; exact: boolean }[] {
  const kind = entryKind(entry);
  const clean = (s: string | undefined): string | undefined => {
    if (s === undefined) return undefined;
    const text = stripInlineFormatting(s).trim();
    return text === '' || text.includes('$') ? undefined : text;
  };
  if (kind === 'acronym') {
    const short = clean(entry.short);
    if (!short) return [];
    const plural = clean(entry.shortPlural) ?? `${short}s`;
    return [{ words: short, exact: true }, { words: plural, exact: true }];
  }
  if (kind !== 'term') return [];
  const term = clean(entry.term ?? entry.long ?? entry.id);
  if (!term) return [];
  const plural = clean(entry.plural ?? entry.longPlural) ?? `${term}s`;
  return [{ words: term, exact: false }, { words: plural, exact: false }];
}

/** The regular expression of one form: its first letter of each word in
 *  either case unless `exact`, a word boundary on each side that is not
 *  Chinese or Japanese. */
function formPattern(words: string, exact: boolean): string {
  let body = '';
  let start = true;
  for (const ch of words) {
    if (/\s/u.test(ch)) { body += '\\s+'; start = true; continue; }
    const lower = ch.toLocaleLowerCase();
    const upper = ch.toLocaleUpperCase();
    body += !exact && start && lower !== upper && lower.length === 1 && upper.length === 1 ? `[${escape(lower)}${escape(upper)}]` : escape(ch);
    start = false;
  }
  const first = [...words][0] ?? '';
  const last = [...words].at(-1) ?? '';
  return `${CJK.test(first) ? '' : `(?<!${WORD})`}${body}${CJK.test(last) ? '' : `(?!${WORD})`}`;
}

/** The forms of every entry checked, longest first: at one place the
 *  longer form wins (`PDF/UA` over `PDF`). */
function formsOf(entries: readonly GlossaryEntry[]): Form[] {
  const out: Form[] = [];
  const seen = new Set<string>();
  for (const entry of entries) {
    if (entry.check === false) continue;
    for (const { words, exact } of wordsOf(entry)) {
      const key = `${exact ? '=' : '~'}${words}`;
      if (seen.has(key)) continue;
      seen.add(key);
      const pattern = formPattern(words, exact);
      out.push({ id: entry.id, pattern, test: new RegExp(`^${pattern}$`, 'u'), length: words.length });
    }
  }
  return out.sort((a, b) => b.length - a.length);
}

const CODE_FENCE_RE = /^\s*(`{3,}|~{3,})/;
const TERMS_OPEN_RE = /^\s*:::\s*terms\b/;
const DIRECTIVE_LINE_RE = /^\s*:{3,}/;
const FENCE_CLOSE_RE = /^\s*:{3,}\s*$/;
const HEADING_RE = /^\s{0,3}#{1,6}(\s|$)/;
const SETEXT_RE = /^\s{0,3}(=+|-+)\s*$/;
const DISPLAY_MATH_RE = /^\s*\$\$/;
const LINK_DEFINITION_RE = /^\s{0,3}\[(?!\^)[^\]]+\]:\s/;
const FOOTNOTE_LABEL_RE = /^\s{0,3}\[\^[^\]]+\]:/;

/** What a prose line's words leave out: code spans, uses, attributes,
 *  links, autolinks and addresses, tags, maths and note calls. */
const INLINE_SKIP_RE = new RegExp([
  '(`+)[\\s\\S]*?\\1',
  ':(?:gls|Gls|glspl|Glspl)(?:\\[[^\\]\\n]*\\])?\\{[^}\\n]*\\}',
  '!?\\[[^\\]\\n]*\\]\\([^)\\n]*\\)',
  '!?\\[[^\\]\\n]*\\]\\[[^\\]\\n]*\\]',
  '\\[\\^[^\\]\\n]*\\]',
  '\\{[^}\\n]*\\}',
  '<!--[\\s\\S]*?-->',
  '<(?:https?:|mailto:)[^>\\s]*>',
  '<\\/?[A-Za-z][^>\\n]*>',
  'https?:\\/\\/[^\\s)]+',
  '\\$\\$[^\\n]*?\\$\\$',
  '\\$[^$\\n]+\\$',
  '\\\\\\([\\s\\S]*?\\\\\\)',
].join('|'), 'g');

/** `line` with what is not prose blanked out, its length kept. */
function proseOf(line: string): string {
  return line.replace(INLINE_SKIP_RE, (m) => m.replace(/[^\n]/g, ' '));
}

/**
 * The places `markdown` writes the words of `entries` out in plain text,
 * in order. Offsets are in `markdown`.
 */
export function unmarkedUses(markdown: string, entries: readonly GlossaryEntry[]): UnmarkedUse[] {
  const forms = formsOf(entries);
  if (forms.length === 0) return [];
  const all = new RegExp(forms.map((f) => f.pattern).join('|'), 'gu');
  const out: UnmarkedUse[] = [];
  const lines: { start: number; text: string }[] = [];
  for (let at = 0; at <= markdown.length;) {
    const nl = markdown.indexOf('\n', at);
    const end = nl === -1 ? markdown.length : nl;
    lines.push({ start: at, text: markdown.slice(at, end) });
    if (nl === -1) break;
    at = nl + 1;
  }
  let code: string | undefined;
  let terms = false;
  let math = false;
  let comment = false;
  for (let i = 0; i < lines.length; i++) {
    const { start, text } = lines[i]!;
    if (code) { if (text.trimStart().startsWith(code)) code = undefined; continue; }
    if (terms) { if (FENCE_CLOSE_RE.test(text)) terms = false; continue; }
    if (math) { if (text.includes('$$')) math = false; continue; }
    if (comment) { if (text.includes('-->')) comment = false; continue; }
    const fence = CODE_FENCE_RE.exec(text);
    if (fence) { code = fence[1]![0]!.repeat(fence[1]!.length); continue; }
    if (TERMS_OPEN_RE.test(text)) { terms = true; continue; }
    if (DISPLAY_MATH_RE.test(text)) {
      // `$$` opening a block that does not close on its own line.
      if (!/\$\$[\s\S]*\$\$/.test(text.trim())) math = true;
      continue;
    }
    if (DIRECTIVE_LINE_RE.test(text) || HEADING_RE.test(text) || LINK_DEFINITION_RE.test(text)) continue;
    // A line a setext underline makes a heading of.
    const next = lines[i + 1]?.text;
    if (text.trim() !== '' && !SETEXT_RE.test(text) && next !== undefined && SETEXT_RE.test(next)) { i++; continue; }
    let prose = proseOf(text);
    const label = FOOTNOTE_LABEL_RE.exec(prose);
    if (label) prose = ' '.repeat(label[0].length) + prose.slice(label[0].length);
    const open = prose.lastIndexOf('<!--');
    if (open >= 0) { prose = prose.slice(0, open); comment = true; }
    all.lastIndex = 0;
    for (let m = all.exec(prose); m; m = all.exec(prose)) {
      const form = forms.find((f) => f.test.test(m![0]));
      if (form) out.push({ id: form.id, text: m[0], sourceStart: start + m.index, sourceEnd: start + m.index + m[0].length });
    }
  }
  return out;
}
