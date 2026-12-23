import type { DirectiveAttrs } from './types.js';
import { asciiDigits } from '../numerals/arabicNumerals.js';

/** An attribute key: ASCII, so ids stay portable. */
const KEY = '[A-Za-z_][A-Za-z0-9_-]*';
/** `=`, or the fullwidth `＝` a Chinese input method types (#181). */
const EQUALS = '[=\\uFF1D]';
/** A value: `"…"`, `'…'`, the curly `“…”` and corner `「…」` quotes a
 *  Chinese input method types (#181), or bare up to the next space. */
const VALUE = `"([^"]*)"|'([^']*)'|\\u201C([^\\u201D]*)\\u201D|\\u300C([^\\u300D]*)\\u300D|([^\\s]+)`;
const TOKEN = `(${KEY})(?:\\s*${EQUALS}\\s*(?:${VALUE}))?`;
/** Pandoc's identifier shorthand: `{#sec-intro}` is `id="sec-intro"`. An
 *  identifier may hold letters of any script, digits and `_ - . :`. */
const ID_TOKEN = '#([\\p{L}\\p{N}_][\\p{L}\\p{N}_.:-]*)';
/** A key in any script (`作者`), which the grammar recognises only to
 *  report it and drop it (see {@link parseAttrBlobStrict}). */
const ANY_KEY = '[\\p{L}_][\\p{L}\\p{N}_-]*';
const NON_ASCII = /[^\x00-\x7F]/;
/** A `key=value` token whose key is written outside ASCII. */
const FOREIGN_TOKEN = `(${ANY_KEY})\\s*${EQUALS}\\s*(?:${VALUE})`;

/** One `key`, `key=value` or `key="value"` of an attribute blob, with where
 *  its value sits in the blob. */
export interface AttrToken {
  key: string;
  value: string;
  /** Offsets of the token in the blob. */
  start: number;
  end: number;
  /** Offsets of the value's text (inside its quotes), when it has one. */
  valueStart?: number;
  valueEnd?: number;
  /** The value was written between quotes. */
  quoted: boolean;
  /** A key without `=`: a flag with an empty value. */
  flag: boolean;
  /** The key holds letters outside ASCII (`作者=曹雪芹`): read so the blob
   *  parses whole, then dropped; `attributeKeyInvalid` reports it. Set by
   *  {@link parseAttrBlobStrict} only. */
  invalidKey?: true;
}

function tokenAt(m: RegExpExecArray): AttrToken {
  const key = m[1]!;
  const groups = [m[2], m[3], m[4], m[5], m[6]];
  const which = groups.findIndex((g) => g !== undefined);
  const start = m.index;
  const end = m.index + m[0].length;
  if (which < 0) return { key, value: '', start, end, quoted: false, flag: true };
  const value = groups[which]!;
  const quoted = which < 4;
  // The value is the end of the match, before its closing quote.
  const valueEnd = end - (quoted ? 1 : 0);
  return { key, value, start, end, valueStart: valueEnd - value.length, valueEnd, quoted, flag: false };
}

function idTokenAt(m: RegExpExecArray): AttrToken {
  const value = m[1]!;
  const start = m.index;
  const end = m.index + m[0].length;
  return { key: 'id', value, start, end, valueStart: start + 1, valueEnd: end, quoted: false, flag: false };
}

const SCAN_ATTRS_RE = new RegExp(`(?:^|(?<=\\s))${ID_TOKEN}|${TOKEN}`, 'gu');
const STRICT_TOKEN_RE = new RegExp(TOKEN, 'y');
const STRICT_ID_RE = new RegExp(ID_TOKEN, 'uy');
const STRICT_FOREIGN_RE = new RegExp(FOREIGN_TOKEN, 'uy');
const INVALID_KEY_RE = new RegExp(ANY_KEY, 'uy');
const QUOTE_CLOSERS: Record<string, string> = { '"': '"', "'": "'", '“': '”', '「': '」' };

/** Every token of an attribute blob, read leniently: anything that is not
 *  a token is skipped (see {@link parseDirectiveAttrs}). */
export function scanDirectiveAttrs(raw: string): AttrToken[] {
  SCAN_ATTRS_RE.lastIndex = 0;
  const out: AttrToken[] = [];
  let m: RegExpExecArray | null;
  while ((m = SCAN_ATTRS_RE.exec(raw)) !== null) {
    if (m[1] !== undefined) out.push(idTokenAt(m));
    else out.push(tokenAt(shiftGroups(m)));
  }
  return out;
}

/** A match of the combined `#id | key=value` grammar as a `key=value`
 *  match (its groups moved down past the id group). */
function shiftGroups(m: RegExpExecArray): RegExpExecArray {
  const shifted = [m[0], ...m.slice(2)] as unknown as RegExpExecArray;
  shifted.index = m.index;
  shifted.input = m.input;
  return shifted;
}

const READ_RE = /[\ue200-\ue27f]/;
const READ_ALL_RE = /[\ue200-\ue27f]/g;

/** Parse the attribute blob inside a `:::name{ ... }` directive, a
 *  `:::container{ ... }` fence or an inline `:ref{ ... }`.
 *  Supports `key="quoted"`, `key='quoted'`, `key=“quoted”`,
 *  `key=「quoted」`, `key=bare`, and bare `key`; `＝` works as `=`.
 *  Attributes may appear in any order; a repeated key keeps the last value.
 *
 *  Lives in its own module so the block parser and the inline-formatting
 *  pre-pass can share it without a circular import. */
export function parseDirectiveAttrs(raw: string): DirectiveAttrs {
  const out: DirectiveAttrs = {};
  // Attributes are data: an escape the inline reading took in them gets
  // its backslash and its character back (`unreadEscapes`, #1801; written
  // here again, the inline formatting imports this module).
  const written = READ_RE.test(raw) ? raw.replace(READ_ALL_RE, (m) => '\\' + String.fromCharCode(m.charCodeAt(0) & 0x7f)) : raw;
  for (const t of scanDirectiveAttrs(written)) out[t.key] = t.value;
  return out;
}

/**
 * The tokens of a blob the attribute grammar reads whole: tokens separated
 * by whitespace (none needed after a quoted value), nothing else. `undefined`
 * when anything in it is not a token (`{x, y}`, `{紅樓|hóng lóu}`), so a
 * heading keeps such braces in its title. A `key=value` whose key is
 * written outside ASCII (`作者=曹雪芹`) counts as a token, marked
 * `invalidKey`, so the other keys of the blob are still read; a flag
 * outside ASCII (`{風月寶鑑}`) is not a token.
 */
export function parseAttrBlobStrict(raw: string): AttrToken[] | undefined {
  const out: AttrToken[] = [];
  let at = 0;
  const skipSpace = (): void => {
    while (at < raw.length && /\s/.test(raw[at]!)) at++;
  };
  skipSpace();
  while (at < raw.length) {
    // A foreign key first: the ASCII grammar would read `author作者=x`
    // as a flag `author` followed by junk.
    STRICT_FOREIGN_RE.lastIndex = at;
    const f = STRICT_FOREIGN_RE.exec(raw);
    let token: AttrToken;
    STRICT_ID_RE.lastIndex = at;
    const id = STRICT_ID_RE.exec(raw);
    if (id) {
      token = idTokenAt(id);
    } else if (f && NON_ASCII.test(f[1]!)) {
      token = { ...tokenAt(f), invalidKey: true };
    } else {
      STRICT_TOKEN_RE.lastIndex = at;
      const m = STRICT_TOKEN_RE.exec(raw);
      if (!m) return undefined;
      token = tokenAt(m);
    }
    at = token.end;
    const before = at;
    skipSpace();
    // Two tokens need a space between them unless a quote closes the first.
    if (at < raw.length && at === before && !token.quoted) return undefined;
    out.push(token);
  }
  return out;
}

/** A key written with letters outside ASCII (`作者=曹雪芹`): the grammar
 *  does not read it, so the attribute is dropped. Offsets into the blob. */
export interface InvalidAttrKey {
  key: string;
  start: number;
  end: number;
}

/**
 * The keys of an attribute blob that hold letters outside ASCII, each
 * followed by `=` or `＝`. Quoted values are skipped, so an `=` inside a
 * value is never read as a key.
 */
export function invalidAttributeKeys(raw: string): InvalidAttrKey[] {
  const out: InvalidAttrKey[] = [];
  let i = 0;
  while (i < raw.length) {
    const ch = raw[i]!;
    const close = QUOTE_CLOSERS[ch];
    if (close !== undefined) {
      const end = raw.indexOf(close, i + 1);
      i = end < 0 ? raw.length : end + 1;
      continue;
    }
    INVALID_KEY_RE.lastIndex = i;
    const m = INVALID_KEY_RE.exec(raw);
    if (!m) {
      i++;
      continue;
    }
    const key = m[0];
    let j = i + key.length;
    while (j < raw.length && /\s/.test(raw[j]!)) j++;
    if ((raw[j] === '=' || raw[j] === '＝') && NON_ASCII.test(key)) {
      out.push({ key, start: i, end: i + key.length });
    }
    i += key.length;
  }
  return out;
}

/** Upper bound on `:::space{lines=N}` — a typo like `lines=100` must not
 *  swallow page after page. */
export const MAX_SPACE_LINES = 20;

/** The body lines a `:::space` directive asks for: its `lines` attribute
 *  (default 1), in any digits (`lines=٢`). `undefined` when the value is
 *  not a positive number up to {@link MAX_SPACE_LINES} — the engine then
 *  falls back to one line and the sandbox flags it. */
export function spaceDirectiveLines(attrs: DirectiveAttrs | undefined): number | undefined {
  const raw = attrs?.lines;
  if (raw === undefined) return 1;
  const n = Number(asciiDigits(raw.trim()));
  if (raw.trim() === '' || !Number.isFinite(n) || n <= 0 || n > MAX_SPACE_LINES) return undefined;
  return n;
}

/** Trailing `{key="value" …}` attribute block on a heading line, e.g.
 *  `# Title {author="I. Zango"}`. The braces must be balanced (no nested
 *  braces) and be the last thing on the line, after a space — or right
 *  after a Chinese or Japanese character, since those titles are written
 *  without one (`# 回目{style="x"}`, #181). The block is taken only when
 *  the attribute grammar reads all of it (see `headingAttrTokens`);
 *  anything else is left in the heading text verbatim. */
export const HEADING_ATTRS_RE = /(?:\s+|(?<=[\p{sc=Han}\p{sc=Hira}\p{sc=Kana}\u3000-\u303F\uFF00-\uFFEF]))\{([^{}]*)\}\s*$/u;

/** The attributes of a heading's trailing `{…}` block, or `undefined` when
 *  the braces stay in the title: the grammar must read the whole blob
 *  (`{x, y}` and `{紅樓|hóng lóu}` stay text), and it must set a value —
 *  flags alone count only after a space (`# Title {draft}`), not glued to
 *  the title (`# 第一回{draft}` stays text). A key written outside ASCII
 *  (`作者=曹雪芹`) is read, so the block still leaves the title and its
 *  other keys apply, and then dropped (`attributeKeyInvalid`). */
export function headingAttrTokens(blob: string, spaced: boolean): ReturnType<typeof parseAttrBlobStrict> {
  const tokens = parseAttrBlobStrict(blob);
  if (!tokens || tokens.length === 0) return undefined;
  if (!spaced && tokens.every((t) => t.flag)) return undefined;
  return tokens;
}
