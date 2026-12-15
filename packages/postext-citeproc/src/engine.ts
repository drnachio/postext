import CSL from 'citeproc';
import type {
  BibliographyOutput,
  CitationClusterInput,
  CitationEngine,
  CitationProcessor,
  CitationProcessorOptions,
  CitationStyleInfo,
  CslItem,
  CslName,
} from 'postext';
import { parseBibtex } from 'postext';
import { STYLE_CATALOG } from './catalog.js';

/** The XML of the styles and locales an engine can use. */
export interface CslSources {
  /** Style id → CSL XML. */
  styles: Readonly<Record<string, string>>;
  /** Locale (`en-US`, `zh-CN`…) → CSL locale XML. */
  locales: Readonly<Record<string, string>>;
}

/** The locale of `wanted` the sources hold: the tag itself, the first one
 *  of its language (`es` → `es-ES`, `zh-Hant` → `zh-TW`), else `en-US`. */
export function pickLocale(locales: Readonly<Record<string, string>>, wanted: string | undefined): string {
  const tag = (wanted ?? 'en-US').replace(/_/g, '-');
  if (locales[tag]) return tag;
  const lower = tag.toLowerCase();
  if (lower.startsWith('zh')) return /hant|tw|hk|mo/.test(lower) ? 'zh-TW' : 'zh-CN';
  if (lower === 'pt-br') return 'pt-BR';
  if (/^sr-latn/.test(lower) && locales['sr-Latn-RS']) return 'sr-Latn-RS';
  const lang = lower.split('-')[0]!;
  const hit = Object.keys(locales).find((k) => k.toLowerCase().split('-')[0] === lang);
  return hit ?? 'en-US';
}

const CJK = /[\p{sc=Han}\p{sc=Hiragana}\p{sc=Katakana}\p{sc=Hangul}]/u;

function escapeHtml(s: string): string {
  return s.replace(/&/g, '&#38;').replace(/</g, '&#60;').replace(/>/g, '&#62;');
}

/** The authors of a work as a sentence names them, for a numbered style
 *  that prints none: "García", "García and Ruiz", "García et al.", "张三等".
 *  In Japanese (`japanese`: the locale is ja) a CJK name takes the
 *  locale's own words, set solid: "夏目と森", "夏目ほか" (ja-JP terms `and`,
 *  `et-al`); Chinese keeps 、 and 等. */
function narrativeAuthors(item: CslItem | undefined, and: string, etAl: string, japanese = false): string {
  const listed: CslName[] = (item?.author ?? item?.editor ?? []) as CslName[];
  const names = listed.filter((n) => !n.literal?.startsWith(ET_AL_MARK) && !isEtAl(n));
  if (names.length === 0) return '';
  const nameOf = (n: CslName): string => n.literal ?? [n['non-dropping-particle'], n.family].filter(Boolean).join(' ');
  const first = nameOf(names[0]!);
  const cjk = CJK.test(first);
  // A list cut short (`and others`, #533) is "et al." whatever its length.
  if (names.length < listed.length) return cjk ? (japanese ? `${first}${etAl}` : `${first}等`) : `${first} ${etAl}`;
  if (names.length === 1) return first;
  if (cjk && japanese) return names.length === 2 ? `${first}${and}${nameOf(names[1]!)}` : `${first}${etAl}`;
  if (names.length === 2) return cjk ? `${first}、${nameOf(names[1]!)}` : `${first} ${and} ${nameOf(names[1]!)}`;
  return cjk ? `${first}等` : `${first} ${etAl}`;
}

/** What stands for BibTeX's `and others` while citeproc-js formats a name
 *  list (it knows no such name): the style writes it as a name, and the
 *  name with the separator before it becomes the locale's "et al." (#533). */
const ET_AL_MARK = 'POSTEXTETALMARK';

/** The letter after {@link ET_AL_MARK}: whether two or more names come
 *  before it (`M`) or one (`O`). CSL puts the list's delimiter before "et
 *  al." when two or more names are shown (`delimiter-precedes-et-al`,
 *  contextual by default), whatever the style sets before its last name;
 *  citeproc-js formats the mark as that last name, and from 2.5 honours
 *  `delimiter-precedes-last="never"` there (Nature: "Smith, J., Doe, J. &
 *  …"), so the comma is put back from this letter (#2135). */
const ET_AL_MANY = 'M';
const ET_AL_ONE = 'O';

/** Whether a name is the `others` that ends a list cut short (`{literal:
 *  'others'}`, or a family name `others` alone). */
function isEtAl(name: CslName | undefined): boolean {
  const text = name?.literal ?? (name?.given ? undefined : name?.family);
  return typeof text === 'string' && text.trim().toLowerCase() === 'others';
}

/** An item whose name lists end in `others` with the mark in its place
 *  (one with no name before it is dropped). */
function markEtAl(item: CslItem): CslItem {
  let out: CslItem | undefined;
  for (const [key, value] of Object.entries(item)) {
    if (!Array.isArray(value) || !value.some((n) => isEtAl(n as CslName))) continue;
    const names = (value as CslName[]).filter((n) => !isEtAl(n));
    out ??= { ...item };
    out[key] = names.length > 0 ? [...names, { literal: `${ET_AL_MARK}${names.length >= 2 ? ET_AL_MANY : ET_AL_ONE}` }] : names;
  }
  return out ?? item;
}

/** The mark and the separator before it as "et al." (`etAl`, in italics
 *  when the style sets its `<et-al>` so). A comma before the last name
 *  stays before "et al." ("Tan, Wei, et al.", "张三, 李四, 等"); an "and"
 *  goes ("Tan, W. et al."). */
/** "et al." kept on one line: the spaces inside the locale's term become
 *  no-break spaces, so a list never ends a line on "et" (#544). */
function keepEtAl(html: string, etAl: string): string {
  const term = escapeHtml(etAl);
  return term.includes(' ') ? html.split(term).join(term.replace(/ /g, '\u00a0')) : html;
}

function writeEtAl(html: string, and: string, etAl: string, italic: boolean): string {
  if (!html.includes(ET_AL_MARK)) return html;
  const andWord = and.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
  const re = new RegExp(`[ \u00a0]*([,，、])?[ \u00a0]*(?:&#38;|&amp;|&|${andWord})?[ \u00a0]*((?:<[^>/]+>)*)${ET_AL_MARK}([${ET_AL_MANY}${ET_AL_ONE}])((?:</[^>]+>)*)(\\.?)`, 'g');
  const term = italic ? `<i>${escapeHtml(etAl)}</i>` : escapeHtml(etAl);
  return html.replace(re, (_m, given: string | undefined, open: string, count: string, close: string, stop: string, at: number) => {
    const before = html.slice(Math.max(0, at - 1), at);
    const comma = given ?? (count === ET_AL_MANY ? ',' : undefined);
    const lead = comma ? `${comma}${CJK.test(comma) ? '' : ' '}` : CJK.test(etAl[0] ?? '') && CJK.test(before) ? '' : ' ';
    return `${lead}${open}${term}${close}${etAl.endsWith('.') ? '' : stop}`;
  });
}

function numericStyle(xml: string): boolean {
  if (/citation-format="numeric"/.test(xml)) return true;
  // `<citation…variable="citation-number"…</citation>` in that order, found
  // by plain searches (the regex with two `[\s\S]*` is quadratic).
  const open = xml.indexOf('<citation');
  const number = open < 0 ? -1 : xml.indexOf('variable="citation-number"', open + '<citation'.length);
  return number >= 0 && xml.indexOf('</citation>', number + 'variable="citation-number"'.length) >= 0;
}

/** The `<citation>` element of a style. */
function citationElement(xml: string): string {
  return /<citation\b[\s\S]*?<\/citation>/.exec(xml)?.[0] ?? '';
}

/** A style as the options ask for it: a numbered style's consecutive
 *  numbers joined into a range or kept apart, and, for notes without
 *  numbers, no "see note 3" for a work cited again. */
export function adjustStyle(xml: string, options: { collapseRanges?: boolean; unnumberedNotes?: boolean }): string {
  let out = xml;
  if (options.collapseRanges !== undefined && numericStyle(xml)) {
    const open = /<citation\b[^>]*>/.exec(out)?.[0];
    if (open) {
      const has = /\scollapse="citation-number"/.test(open);
      if (options.collapseRanges && !/\scollapse=/.test(open)) out = out.replace(open, open.replace('<citation', '<citation collapse="citation-number"'));
      else if (!options.collapseRanges && has) out = out.replace(open, open.replace(/\scollapse="citation-number"/, ''));
    }
  }
  if (options.unnumberedNotes) {
    // A branch for a later citation that points back to the first note
    // never applies: the work is written out again.
    out = unnumberedNoteBranches(out);
  }
  return out;
}

const NOTE_NUMBER = 'first-reference-note-number';

/**
 * Every `<if position="subsequent">` (or `<else-if …>`) branch that names
 * the first note's number before any nested `<if>` of its kind opens or
 * closes, turned into a branch on a variable no item has: what a global
 * replace of
 * `/<(if|else-if) position="subsequent">((?:(?!<\/?\1[\s>])[\s\S])*?first-reference-note-number[\s\S]*?)<\/\1>/`
 * gives, by searches that each read the style once (from every branch,
 * the regex reads on to the end when nothing closes it).
 */
function unnumberedNoteBranches(xml: string): string {
  // Searches whose answers carry over: the first match at or after `from`
  // stands for every later `from` up to it.
  const memo = new Map<string, { from: number; at: number }>();
  const find = (key: string, re: RegExp, from: number): number => {
    const m = memo.get(key);
    if (m && m.from <= from && (m.at < 0 || m.at >= from)) return m.at;
    re.lastIndex = from;
    const at = re.exec(xml)?.index ?? -1;
    memo.set(key, { from, at });
    return at;
  };
  const noteNumber = new RegExp(NOTE_NUMBER, 'g');
  const nested = { if: /<\/?if[\s>]/g, 'else-if': /<\/?else-if[\s>]/g };
  const closing = { if: /<\/if>/g, 'else-if': /<\/else-if>/g };
  const branch = /<(if|else-if) position="subsequent">/g;
  let out = '';
  let last = 0;
  for (let m = branch.exec(xml); m; m = branch.exec(xml)) {
    const tag = m[1] as 'if' | 'else-if';
    const bodyStart = m.index + m[0].length;
    const note = find('note', noteNumber, bodyStart);
    // No nested branch of the kind may open or close before the note.
    const blocked = note < 0 ? -1 : find(`nested-${tag}`, nested[tag], bodyStart);
    const close = note < 0 || (blocked >= 0 && blocked < note) ? -1 : find(`close-${tag}`, closing[tag], note + NOTE_NUMBER.length);
    if (close < 0) {
      // The regex retries from the next character.
      branch.lastIndex = m.index + 1;
      continue;
    }
    out += `${xml.slice(last, m.index)}<${tag} variable="postext-unnumbered-note">${xml.slice(bodyStart, close)}</${tag}>`;
    last = close + `</${tag}>`.length;
    branch.lastIndex = last;
  }
  return out + xml.slice(last);
}

/** Whether a `macro="…"` attribute's value names a locator (as
 *  `/macro="[^"]*locator[^"]*"/` tests, without its quadratic retries). */
function macroNamesLocator(xml: string): boolean {
  for (let at = xml.indexOf('macro="'); at >= 0; at = xml.indexOf('macro="', at + 1)) {
    const end = xml.indexOf('"', at + 'macro="'.length);
    // No closing quote: none for a later attribute either.
    if (end < 0) return false;
    if (xml.slice(at + 'macro="'.length, end).includes('locator')) return true;
  }
  return false;
}

/** Short locator labels, for a numbered style whose citation leaves the
 *  locator out. */
const LOCATOR_LABELS: Readonly<Record<string, string>> = {
  page: 'p.', chapter: 'chap.', section: 'sec.', figure: 'fig.', volume: 'vol.', note: 'n.', line: 'l.', paragraph: 'para.', column: 'col.', verse: 'v.',
};

/** The locator a numbered style left out, added to its marker: GB/T 7714
 *  sets the page after the number, raised like it ("[5]45"); a raised
 *  marker takes the locator in parentheses ("¹(p. 33)"), a bracketed one
 *  inside its brackets ("[1, p. 33]"). */
function withLocator(html: string, locator: string, label: string | undefined, chinese: boolean): string {
  const word = chinese && (label ?? 'page') === 'page' ? '' : LOCATOR_LABELS[label ?? 'page'] ?? '';
  const loc = escapeHtml(word ? `${word}\u00a0${locator}` : locator);
  if (/<\/sup>$/.test(html)) return chinese ? `${html}<sup>${loc}</sup>` : `${html}<sup>(${loc})</sup>`;
  if (/[\])]$/.test(html)) return `${html.slice(0, -1)}, ${loc}${html.slice(-1)}`;
  return `${html} ${loc}`;
}

const FULL_WIDTH: Readonly<Record<string, string>> = { '(': '（', ')': '）', ',': '，', ';': '；', ':': '：' };

/**
 * An author-date citation in Chinese text with the full-width marks the
 * text around it uses: "（施雅风等，1988；刘时银等，2015）", not
 * "(施雅风等, 1988; 刘时银等, 2015)" (GB/T 7714—2015 writes ASCII ones;
 * the 2025 edition already writes these). Tags and character references
 * are left alone; the spaces around a full-width mark go, its blank is
 * its own.
 */
export function fullWidthCitation(html: string): string {
  return html
    .split(/(<[^>]*>|&#?\w+;)/)
    .map((part, i) => (i % 2 === 1 ? part : part.replace(/[(),;:]/g, (c) => FULL_WIDTH[c]!)))
    .join('')
    .replace(/[ \u00a0]*([（），；：])[ \u00a0]*/g, '$1');
}

/** A citation engine over citeproc-js and the given CSL sources. */
export function createCiteprocEngine(sources: CslSources): CitationEngine {
  return {
    styles: (): readonly CitationStyleInfo[] => STYLE_CATALOG.filter((s) => Object.hasOwn(sources.styles, s.id)),
    parseBibtex: (source: string) => parseBibtex(source),
    createProcessor(options: CitationProcessorOptions): CitationProcessor {
      const xml = adjustStyle(
        options.style.trimStart().startsWith('<') ? options.style : (sources.styles[options.style] ?? sources.styles.apa!),
        options,
      );
      // A numbered style whose citation prints no locator (Vancouver,
      // Nature, GB/T 7714): the wrapper adds it.
      const citation = citationElement(xml);
      const dropsLocator = !(citation.includes('variable="locator"') || macroNamesLocator(citation));
      const items = new Map(options.items.map((i) => [i.id, markEtAl(i)]));
      const locale = pickLocale(sources.locales, options.locale);
      const sys = {
        retrieveLocale: (lang: string) => sources.locales[pickLocale(sources.locales, lang)] ?? sources.locales['en-US'],
        retrieveItem: (id: string) => items.get(id),
      };
      const engine = new CSL.Engine(sys, xml, locale, true);
      engine.opt.development_extensions.wrap_url_and_doi = true;
      engine.setOutputFormat('html');
      const kind: CitationProcessor['kind'] = engine.opt.class === 'note' ? 'note' : 'in-text';
      const numeric = numericStyle(xml);
      const chineseText = locale.startsWith('zh');
      const japanese = locale.startsWith('ja');
      const and = engine.getTerm('and') || 'and';
      const etAl = engine.getTerm('et-al') || 'et al.';
      const etAlItalic = /<et-al\b[^>]*font-style="italic"/.test(xml);
      let cited: string[] = [];
      return {
        kind,
        numeric,
        terms: { and, etAl },
        cite(clusters: readonly CitationClusterInput[]): string[] {
          const known = clusters.map((c) => ({ ...c, items: c.items.filter((it) => items.has(it.id)) }));
          // An author-date or author-page style writes "García (2020)"
          // itself; a numbered or a note style does not.
          const composite = (c: CitationClusterInput): boolean => c.mode === 'narrative' && kind === 'in-text' && !numeric;
          const citations = known.map((c, index) => ({
            citationID: `c${index}`,
            citationItems: c.items.map((it) => ({
              id: it.id,
              ...(it.locator ? { locator: it.locator, label: it.label ?? 'page' } : {}),
              // Affixes are CSL rich text (`<i>`, `<b>`…, #528), which
              // citeproc-js reads and escapes itself.
              ...(it.prefix ? { prefix: it.prefix } : {}),
              // citeproc-js repeats a composite citation's suffix after the
              // name ("García, see (2020, see)"): it goes in below.
              ...(it.suffix && !composite(c) ? { suffix: it.suffix } : {}),
              ...(it.suppressAuthor ? { 'suppress-author': true } : {}),
            })),
            properties: {
              noteIndex: c.noteIndex ?? 0,
              ...(composite(c) ? { mode: 'composite' } : {}),
            },
          }));
          const withItems = citations.filter((c) => c.citationItems.length > 0);
          const out = withItems.length > 0 ? engine.rebuildProcessorState(withItems, 'html') : [];
          const byId = new Map(out.map(([id, , html]) => [id, html]));
          cited = [...new Set(known.flatMap((c) => c.items.map((it) => it.id)))];
          return known.map((c, index) => {
            let html = byId.get(`c${index}`) ?? '';
            const single = c.items.length === 1 ? c.items[0]! : undefined;
            if (numeric && dropsLocator && kind === 'in-text' && single?.locator && html) {
              html = withLocator(html, single.locator, single.label, locale.startsWith('zh') || /gb-t-7714|GB\/T 7714/i.test(xml.slice(0, 4000)));
            }
            // "p. 33" stays on one line.
            html = html.replace(/(^|[\s(>])(\p{L}{1,6}\.) (?=[\dIVXLCivxlc])/gu, '$1$2\u00a0');
            if (c.mode === 'narrative' && kind === 'in-text' && numeric && c.items.length > 0) {
              const who = c.items.map((it) => narrativeAuthors(items.get(it.id), and, etAl, japanese)).filter(Boolean).join('; ');
              const glue = /^<sup>/.test(html) || CJK.test(who) ? '' : ' ';
              return who ? keepEtAl(`${escapeHtml(who)}${glue}${html}`, etAl) : html;
            }
            html = writeEtAl(html.replace(/\[?NO_PRINTED_FORM\]?\s*/g, ''), and, etAl, etAlItalic);
            // A narrative citation's suffix inside its parentheses: "García
            // (2020, p. 3, see also)".
            const suffix = composite(c) ? c.items[c.items.length - 1]?.suffix : undefined;
            if (suffix && html) {
              const rich = suffix.replace(/&(?!#?\w+;)/g, '&#38;');
              const glue = /^[\s\p{P}]/u.test(suffix) ? '' : ' ';
              html = /\)\s*$/.test(html) ? html.replace(/\)(\s*)$/, `${glue}${rich})$1`) : `${html.trimEnd()}${glue}${rich}`;
            }
            if (chineseText && kind === 'in-text' && !numeric) html = fullWidthCitation(html);
            html = keepEtAl(html, etAl);
            // An author-page style with nothing for the parentheses (MLA,
            // "as Stillinger records") leaves the space before them.
            return c.mode === 'narrative' && kind === 'in-text' && !numeric ? html.trim() : html;
          });
        },
        bibliography(ids?: readonly string[]): BibliographyOutput {
          const uncited = (ids ?? []).filter((id) => items.has(id) && !cited.includes(id));
          if (uncited.length > 0) engine.updateUncitedItems(uncited);
          const result = engine.makeBibliography();
          if (!result) return { entries: [], hangingIndent: false, labelColumn: false, entrySpacing: 0 };
          const [meta, html] = result;
          const wanted = ids ? new Set(ids) : undefined;
          const entries: BibliographyOutput['entries'] = [];
          meta.entry_ids.forEach((group, i) => {
            const id = group[0]!;
            if (wanted && !wanted.has(id)) return;
            const raw = html[i] ?? '';
            const label = /<div class="csl-left-margin">([\s\S]*?)<\/div>/.exec(raw)?.[1]?.trim();
            const body = /<div class="csl-right-inline">([\s\S]*?)<\/div>\s*<\/div>\s*$/.exec(raw)?.[1]
              ?? /<div class="csl-entry">([\s\S]*?)<\/div>\s*$/.exec(raw)?.[1]
              ?? raw;
            const entry = writeEtAl(body.replace(/\s+/g, ' ').trim(), and, etAl, etAlItalic);
            entries.push({ id, html: keepEtAl(entry, etAl), ...(label ? { label } : {}) });
          });
          return {
            entries,
            hangingIndent: Boolean(meta.hangingindent),
            labelColumn: Boolean(meta['second-field-align']),
            entrySpacing: meta.entryspacing ?? 0,
          };
        },
        citationNumbers(): ReadonlyMap<string, number> {
          return new Map(Object.values(engine.registry.registry).map((r) => [r.id, r.seq]));
        },
      };
    },
  };
}
