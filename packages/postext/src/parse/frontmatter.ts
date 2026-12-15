import { parseYaml } from './yaml/parse.js';
import type { DocumentMetadata } from '../types.js';
import { languageOf, localeScript } from '../hyphenation/locale.js';

export interface ParsedFrontmatter {
  metadata: DocumentMetadata;
  content: string;
  /** Character offset in the original markdown where `content` begins. */
  contentOffset: number;
  /** Source range of every top-level field's value (quotes excluded), keyed
   *  by field name — what a design element such as `{title}` maps back to.
   *  Absent when there is no frontmatter block. */
  fieldSources?: Record<string, { start: number; end: number }>;
  /** Set when the block does not parse (YAML a reader is still typing, an
   *  unclosed quote): `metadata` is then empty and `content` is the text
   *  after the block's closing line, as with a block that parses. */
  error?: FrontmatterError;
}

/** Why a front-matter block could not be read, and where it is. */
export interface FrontmatterError {
  /** The parser's reason, with the line and column it stopped at
   *  (`unexpected end of the stream within a double quoted scalar (3:1)`). */
  message: string;
  /** The block's source range, from its opening `---` to the end of its
   *  closing line (or of the text, when it is never closed). */
  sourceStart: number;
  sourceEnd: number;
}

/** Offsets of the `key: value` values of a frontmatter block: line 1 is the
 *  opening `---`, the block ends at the next `---` line; a value is what
 *  follows the first colon, trimmed, minus surrounding quotes. */
export function frontmatterFieldSources(markdown: string): Record<string, { start: number; end: number }> | undefined {
  if (!/^---[ \t]*\r?\n/.test(markdown)) return undefined;
  const out: Record<string, { start: number; end: number }> = {};
  let pos = markdown.indexOf('\n') + 1;
  while (pos < markdown.length) {
    const nl = markdown.indexOf('\n', pos);
    const lineEnd = nl === -1 ? markdown.length : nl;
    const line = markdown.slice(pos, lineEnd).replace(/\r$/, '');
    if (/^(---|\.\.\.)[ \t]*$/.test(line)) break;
    const m = /^([A-Za-z_][\w-]*)\s*:\s*(.*)$/.exec(line);
    if (m && !(m[1]! in out)) {
      let start = pos + line.indexOf(':') + 1;
      while (start < lineEnd && /[ \t]/.test(markdown[start]!)) start++;
      let end = pos + line.length;
      while (end > start && /[ \t]/.test(markdown[end - 1]!)) end--;
      if (end - start >= 2 && /^["']$/.test(markdown[start]!) && markdown[end - 1] === markdown[start]) {
        start++;
        end--;
      }
      out[m[1]!] = { start, end };
    }
    if (nl === -1) break;
    pos = nl + 1;
  }
  return out;
}

/** The metadata fields the engine prints (`{title}`, `{subtitle}`,
 *  `{author}`, `{publishDate}`; the PDF title and author). */
const METADATA_TEXT_FIELDS = ['title', 'subtitle', 'author', 'publishDate'] as const;

/**
 * The locale a date is written in for a document in `locale`: the tag
 * itself, with two Unicode extensions added where it names none.
 * - Arabic is pinned to the Gregorian calendar (`-u-ca-gregory`): a runtime
 *   may default a region to the Hijri one (`ar-SA` to Umm al-Qura in some
 *   ICU versions), and a book prints the date its front matter gives. A tag
 *   that names a calendar keeps it: `ar-u-ca-islamic` writes
 *   `23 ربيع الآخر 1448 هـ`.
 * - `numberingSystem` (`'arab'`, `'latn'`…), when given, sets the digits —
 *   the hook for the document's digit system, so a date's digits follow the
 *   page numbers' (`٤ أكتوبر ٢٠٢٦` where those are Arabic-Indic). A tag
 *   that names its digits (`ar-EG-u-nu-latn`) keeps them; with neither, the
 *   runtime's default for the tag applies (bare `ar`: 0–9; `ar-EG`: ٠–٩).
 * A tag the runtime rejects is returned as given.
 */
export function dateLocaleOf(locale: string, numberingSystem?: string): string {
  const arabic = languageOf(locale) === 'ar';
  if (!arabic && !numberingSystem) return locale;
  try {
    const tag = new Intl.Locale(locale.trim().replace(/_/g, '-'));
    const options: Intl.LocaleOptions = {};
    if (arabic && !tag.calendar) options.calendar = 'gregory';
    if (numberingSystem && !tag.numberingSystem) options.numberingSystem = numberingSystem;
    return Object.keys(options).length > 0 ? new Intl.Locale(tag, options).toString() : locale;
  } catch {
    return locale;
  }
}

/** The separator of a list value (`author: [A, B]`): the Arabic comma in a
 *  language written in Arabic script, a comma elsewhere. */
function listSeparator(locale: string | undefined): string {
  return locale && localeScript(locale) === 'Arab' ? '، ' : ', ';
}

/** `YYYY-MM-DD` of a date's UTC calendar day. */
function isoDay(date: Date): string {
  return date.toISOString().slice(0, 10);
}

/**
 * The text a metadata value prints as. YAML frontmatter is typed —
 * `title: 1984` parses as a number, `publishDate: 2026-09-24` as a `Date`,
 * `author: [Ana, Luis]` as a list — so a value is coerced rather than
 * dropped: strings as they are, numbers and booleans as written, a date as
 * its calendar day (long form in `locale` — see {@link dateLocaleOf} for
 * the calendar and the digits, which `numberingSystem` may set — ISO
 * `YYYY-MM-DD` without one), a list as its items joined by `, ` (`، ` in
 * an Arabic-script language). `undefined` for anything else (an object,
 * `null`, an invalid date).
 */
export function metadataText(value: unknown, locale?: string, numberingSystem?: string): string | undefined {
  if (typeof value === 'string') return value;
  if (typeof value === 'number') return Number.isFinite(value) ? String(value) : undefined;
  if (typeof value === 'boolean' || typeof value === 'bigint') return String(value);
  if (value instanceof Date) {
    if (Number.isNaN(value.getTime())) return undefined;
    if (!locale) return isoDay(value);
    // YAML dates are UTC midnights: format in UTC so the day never shifts
    // with the reader's time zone.
    try {
      return new Intl.DateTimeFormat(dateLocaleOf(locale, numberingSystem), { dateStyle: 'long', timeZone: 'UTC' }).format(value);
    } catch {
      return isoDay(value);
    }
  }
  if (Array.isArray(value)) {
    const items = value.map((v) => metadataText(v, locale, numberingSystem)).filter((v): v is string => v !== undefined && v !== '');
    return items.length > 0 ? items.join(listSeparator(locale)) : undefined;
  }
  return undefined;
}

/** `metadata` with the printed fields (`title`, `subtitle`, `author`,
 *  `publishDate`) coerced to text by {@link metadataText}; a field that has
 *  no text form is dropped. Other keys are kept as parsed. `numberingSystem`
 *  sets the digits of a date (see {@link dateLocaleOf}). */
export function normalizeMetadata(metadata: DocumentMetadata, locale?: string, numberingSystem?: string): DocumentMetadata {
  let out: DocumentMetadata | undefined;
  for (const key of METADATA_TEXT_FIELDS) {
    const value: unknown = metadata[key];
    if (value === undefined || typeof value === 'string') continue;
    out ??= { ...metadata };
    const text = metadataText(value, locale, numberingSystem);
    if (text === undefined) delete out[key];
    else out[key] = text;
  }
  return out ?? metadata;
}

interface FrontmatterSplit {
  lang: string;
  yaml: string;
  blockEnd: number;
  content: string;
}

function isClosingFence(line: string): boolean {
  const prefix = line.slice(0, 3);
  if (prefix !== '---' && prefix !== '...') return false;
  for (let i = 3; i < line.length; i++) {
    const c = line.charCodeAt(i);
    if (c !== 32 && c !== 9) return false;
  }
  return true;
}

/** Split a leading front-matter block, without parsing it: the block opens
 *  with `---` (a fourth `-` makes it no block), the rest of that line names
 *  its language, and it closes at the next `---` or `...` line; the body is
 *  what follows, minus one line break. `undefined` when there is no block. */
function splitFrontmatter(text: string): FrontmatterSplit | undefined {
  if (!text.startsWith('---') || text.charCodeAt(3) === 45) return undefined;
  const firstNl = text.indexOf('\n');
  if (firstNl === -1) {
    return { lang: text.slice(3).trim(), yaml: '', blockEnd: text.length, content: '' };
  }
  const line1End = firstNl > 0 && text.charCodeAt(firstNl - 1) === 13 ? firstNl - 1 : firstNl;
  const lang = text.slice(3, line1End).trim();
  const yamlStart = firstNl + 1;
  let pos = yamlStart;
  while (pos <= text.length) {
    const nl = text.indexOf('\n', pos);
    const lineEnd = nl === -1 ? text.length : nl;
    const rawLine = lineEnd > pos && text.charCodeAt(lineEnd - 1) === 13 ? text.slice(pos, lineEnd - 1) : text.slice(pos, lineEnd);
    if (isClosingFence(rawLine)) {
      const blockEnd = nl === -1 ? text.length : nl + 1;
      return { lang, yaml: text.slice(yamlStart, pos), blockEnd, content: text.slice(blockEnd) };
    }
    if (nl === -1) break;
    pos = nl + 1;
  }
  return { lang, yaml: text.slice(yamlStart), blockEnd: text.length, content: '' };
}

/** The YAML reason of a parse failure, with the line (in `markdown`) and
 *  column it stopped at when the parser gives them. */
function frontmatterErrorMessage(error: unknown): string {
  const e = error as { reason?: unknown; message?: unknown; mark?: { line?: unknown; column?: unknown } } | null;
  const reason = typeof e?.reason === 'string' && e.reason ? e.reason : typeof e?.message === 'string' ? e.message.split('\n')[0]! : String(error);
  const line = e?.mark?.line;
  const column = e?.mark?.column;
  return typeof line === 'number' && typeof column === 'number' ? `${reason} (${line + 1}:${column + 1})` : reason;
}

/**
 * The front matter of `markdown` and the text after it. Never throws: a
 * block that does not parse (YAML being typed, an unclosed quote) gives no
 * metadata, the text after the block as `content`, and the reason in
 * `error` — `collectContentWarnings` reports it as `invalidFrontmatter`.
 */
export function extractFrontmatter(markdown: string): ParsedFrontmatter {
  const bom = markdown.charCodeAt(0) === 0xfeff ? 1 : 0;
  const text = bom ? markdown.slice(1) : markdown;
  const split = splitFrontmatter(text);
  if (!split) {
    return { metadata: {}, content: text, contentOffset: bom };
  }

  let data: unknown;
  let error: FrontmatterError | undefined;
  const lang = split.lang.toLowerCase();
  try {
    if (lang === 'js' || lang === 'javascript') {
      throw new Error('a JavaScript front-matter block is not run');
    }
    if (lang === 'json') {
      data = split.yaml.trim() ? JSON.parse(split.yaml) : {};
    } else {
      data = parseYaml(split.yaml, 1);
    }
  } catch (e) {
    data = {};
    error = { message: frontmatterErrorMessage(e), sourceStart: bom, sourceEnd: bom + split.blockEnd };
  }

  const content = split.content;
  const contentOffset = bom + split.blockEnd;
  const fieldSources = !error ? frontmatterFieldSources(text) : undefined;
  if (fieldSources && bom) {
    for (const key of Object.keys(fieldSources)) {
      fieldSources[key]!.start += bom;
      fieldSources[key]!.end += bom;
    }
  }
  // A block of YAML that is not a mapping (a bare list or scalar) names no
  // fields.
  const metadata = data !== null && typeof data === 'object' && !Array.isArray(data) ? (data as DocumentMetadata) : {};
  return { metadata, content, contentOffset, ...(fieldSources ? { fieldSources } : {}), ...(error ? { error } : {}) };
}
