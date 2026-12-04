// A book's retail listing checked against a platform's rules (#1777): the
// front matter's `keywords` and `description`, as KDP takes them. What the
// listing shows before "Read more" is `listingPreview`.

import type { DocumentMetadata } from '../types/content.js';
import type { ListingRules } from '../types/output/production.js';
import { metadataText } from '../parse/frontmatter.js';

export type ListingIssue =
  | { kind: 'listingKeywordsTooMany'; platform: string; count: number; max: number }
  | { kind: 'listingKeywordTooLong'; platform: string; keyword: string; bytes: number; max: number }
  | { kind: 'listingKeywordRepeated'; keyword: string; of: string }
  | { kind: 'listingKeywordInTitle'; keyword: string }
  | { kind: 'listingKeywordBanned'; platform: string; keyword: string; term: string }
  | { kind: 'listingDescriptionTooLong'; platform: string; chars: number; max: number }
  | { kind: 'listingDescriptionTag'; platform: string; tag: string }
  | { kind: 'listingDescriptionLink'; text: string };

/** Characters of a "Read more" fold on a phone, about. */
export const LISTING_PREVIEW_CHARS = 220;

/** The listing's keywords: a front-matter list, or one line split at `;`
 *  (or at `,` when it has no `;`). */
export function listingKeywords(metadata: DocumentMetadata | undefined): string[] {
  const value = metadata?.keywords;
  const items = Array.isArray(value)
    ? value.map((v) => metadataText(v) ?? '')
    : (() => {
        const line = metadataText(value) ?? '';
        return line.split(/[;\n]/).length > 1 ? line.split(/[;\n]/) : line.split(',');
      })();
  return items.map((k) => k.trim()).filter((k) => k.length > 0);
}

/** The listing's description, as written (HTML tags kept). */
export function listingDescription(metadata: DocumentMetadata | undefined): string {
  return (metadataText(metadata?.description) ?? '').trim();
}

const ENTITIES: Record<string, string> = { amp: '&', lt: '<', gt: '>', quot: '"', apos: "'", nbsp: ' ' };

/** Tags that end a line or a block: a reader sees a space there. */
const BREAKING = /^(?:br|\/p|\/li|\/h[1-6])$/;

/** The text with every tag (from a "<" to the next ">") replaced by what
 *  `onTag` returns for its name, lower-cased, with "/" kept on a closing tag
 *  and "" when no name follows the "<". An unclosed "<" ends the text.
 *  One pass with indexOf: no regular expression backtracks over a tag, and
 *  no "<" survives to start one. */
function scanTags(html: string, onTag: (name: string) => string): string {
  let out = '';
  let at = 0;
  for (;;) {
    const open = html.indexOf('<', at);
    if (open < 0) return out + html.slice(at);
    out += html.slice(at, open);
    const close = html.indexOf('>', open + 1);
    if (close < 0) return out;
    const inner = html.slice(open + 1, close);
    const slash = inner.startsWith('/') ? '/' : '';
    const name = /^[a-z][a-z0-9]*/i.exec(inner.slice(slash.length))?.[0];
    out += onTag(name ? slash + name.toLowerCase() : '');
    at = close + 1;
  }
}

/** A description as a reader sees it: tags dropped, entities read,
 *  spaces collapsed. */
export function listingText(description: string): string {
  return scanTags(description, (tag) => (BREAKING.test(tag) ? ' ' : ''))
    .replace(/&(#\d+|#x[0-9a-f]+|[a-z]+);/gi, (m, e: string) => {
      if (e[0] !== '#') return ENTITIES[e.toLowerCase()] ?? m;
      const code = e[1] === 'x' || e[1] === 'X' ? parseInt(e.slice(2), 16) : parseInt(e.slice(1), 10);
      return Number.isFinite(code) && code > 0 && code <= 0x10ffff ? String.fromCodePoint(code) : m;
    })
    .replace(/\s+/g, ' ')
    .trim();
}

/** What a listing shows before its "Read more": the first `chars`
 *  characters of the text, cut at a space, and whether it was cut. */
export function listingPreview(description: string, chars = LISTING_PREVIEW_CHARS): { text: string; cut: boolean } {
  const text = listingText(description);
  const points = [...text];
  if (points.length <= chars) return { text, cut: false };
  const head = points.slice(0, chars).join('');
  const space = head.lastIndexOf(' ');
  return { text: `${(space > chars / 2 ? head.slice(0, space) : head).trimEnd()}…`, cut: true };
}

const utf8Bytes = (s: string) => new TextEncoder().encode(s).length;

/** The words of a text, lower case and without accents. */
function wordsOf(s: string): string[] {
  return s.normalize('NFKD').replace(/\p{M}/gu, '').toLowerCase().split(/[^\p{L}\p{N}]+/u).filter(Boolean);
}

/** A word's English singular, roughly: `mysteries` → `mystery`,
 *  `novels` → `novel`. */
const singular = (w: string) => (w.length > 4 && w.endsWith('ies') ? `${w.slice(0, -3)}y` : w.length > 3 && w.endsWith('s') && !w.endsWith('ss') ? w.slice(0, -1) : w);

/** A keyword's identity: its words in the singular. */
const keyOf = (k: string) => wordsOf(k).map(singular).join(' ');

const escapeRe = (s: string) => s.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');

/** A term matched whole: not inside a longer word. */
function hasTerm(text: string, term: string): boolean {
  return new RegExp(`(?<![\\p{L}\\p{N}])${escapeRe(term)}(?![\\p{L}\\p{N}])`, 'iu').test(text);
}

const DOMAIN = /^[\w-]+(?:\.[\w-]+)+$/;

/** A web address or an e-mail address in a word of the text. */
function linkIn(text: string): string | undefined {
  for (const raw of text.split(/\s+/)) {
    const t = raw.replace(/^[("'¿¡]+|[)"'.,;:!?]+$/g, '');
    if (/^https?:\/\//i.test(t) || /^www\./i.test(t)) return t;
    const at = t.indexOf('@');
    if (at > 0 && /^[\w.+-]+$/.test(t.slice(0, at)) && DOMAIN.test(t.slice(at + 1))) return t;
  }
  return undefined;
}

/** The listing's issues under a platform's rules. */
export function lintListing(metadata: DocumentMetadata | undefined, rules: ListingRules): ListingIssue[] {
  const issues: ListingIssue[] = [];
  const { platform } = rules;
  const keywords = listingKeywords(metadata);
  const max = rules.keywords?.max;
  if (max !== undefined && keywords.length > max) issues.push({ kind: 'listingKeywordsTooMany', platform, count: keywords.length, max });
  const titleWords = new Set(wordsOf([metadata?.title, metadata?.subtitle, metadata?.author].map((v) => metadataText(v) ?? '').join(' ')));
  const seen = new Map<string, string>();
  for (const keyword of keywords) {
    const bytes = utf8Bytes(keyword);
    const maxBytes = rules.keywords?.maxBytes;
    if (maxBytes !== undefined && bytes > maxBytes) issues.push({ kind: 'listingKeywordTooLong', platform, keyword, bytes, max: maxBytes });
    const key = keyOf(keyword);
    const before = seen.get(key);
    if (before !== undefined) issues.push({ kind: 'listingKeywordRepeated', keyword, of: before });
    else seen.set(key, keyword);
    const words = wordsOf(keyword);
    if (words.length > 0 && words.every((w) => titleWords.has(w))) issues.push({ kind: 'listingKeywordInTitle', keyword });
    const term = rules.bannedTerms?.find((t) => hasTerm(keyword, t));
    if (term !== undefined) issues.push({ kind: 'listingKeywordBanned', platform, keyword, term });
  }
  const description = listingDescription(metadata);
  if (description) {
    const chars = [...description].length;
    const maxChars = rules.description?.maxChars;
    if (maxChars !== undefined && chars > maxChars) issues.push({ kind: 'listingDescriptionTooLong', platform, chars, max: maxChars });
    const allowed = rules.description?.tags;
    if (allowed) {
      const own = new Set(allowed.map((t) => t.toLowerCase()));
      const reported = new Set<string>();
      scanTags(description, (name) => {
        const tag = name.replace(/^\//, '');
        if (tag && !own.has(tag) && !reported.has(tag)) {
          reported.add(tag);
          issues.push({ kind: 'listingDescriptionTag', platform, tag });
        }
        return '';
      });
    }
    const link = linkIn(listingText(description));
    if (link) issues.push({ kind: 'listingDescriptionLink', text: link });
  }
  return issues;
}
