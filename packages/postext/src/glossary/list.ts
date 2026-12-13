// `:::glossary{list=…}` (#1961): the list of a glossary, expanded before
// layout into a `:::paragraphs` run of entries (as the bibliography is),
// each its headword, its definition and the pages its uses landed on — the
// pages read from the uses' index marks in the book's outline, as the
// back-of-book index reads its own.

import type { ContentBlock, InlineSpan } from '../parse/index.js';
import { parseInlineFormatting } from '../parse/inlineFormatting.js';
import type { OutlineEntry, ResolvedParagraphStyleConfig } from '../types.js';
import type { ContentWarning, ResolvedConfig } from '../vdt.js';
import type { GlossaryCarry, GlossaryEntry, GlossaryListConfig } from '../types/structure/glossary.js';
import { DEFAULT_GLOSSARY_CONFIG } from '../defaults/structure/glossary.js';
import { buildIndexTree, collatorFor, indexLocale, labelsFor, rangeEnd, seeLabelCase } from '../pipeline/contents/indexDirective/tree.js';
import { entriesOfTerms, entryKind, entryList, headwordOf, mergeEntries, sortKeyOf } from './entries.js';
import { GLOSSARY_INDEX } from './uses.js';

export const GLOSSARY_STYLE_ID = '__postext-glossary';
const GLOSSARY_CONTAINER_BASE = 2_100_000;

/** Whether the parsed content prints a glossary list. */
export function hasGlossaryDirective(blocks: readonly ContentBlock[]): boolean {
  return blocks.some((b) => b.type === 'directive' && b.directiveName === 'glossary');
}

/** The entries a document knows: the book's (its carry) and its own
 *  `:::terms` blocks. */
export function documentEntries(blocks: readonly ContentBlock[], carry?: GlossaryCarry): GlossaryEntry[] {
  let entries = carry?.entries ?? [];
  for (const b of blocks) {
    if (b.type === 'directive' && b.directiveName === 'terms') {
      entries = mergeEntries(entries, entriesOfTerms({ body: b.rawBody ?? '', sourceStart: b.sourceStart, sourceEnd: b.sourceEnd }));
    }
  }
  return entries;
}

/** The lists a directive names (`list="abbreviations symbols"`); none: all. */
function listsOf(directive: ContentBlock): Set<string> | undefined {
  const raw = directive.directiveAttrs?.list?.trim();
  if (!raw) return undefined;
  return new Set(raw.split(/[\s,]+/).filter((s) => s !== ''));
}

interface Pages {
  from: number;
  to: number;
  fromLabel: string;
  toLabel: string;
}

/** The blocks with every `:::glossary` replaced by its entries, and the
 *  warnings of the lists. */
export function expandGlossaryDirectives(
  blocks: readonly ContentBlock[],
  outline: readonly OutlineEntry[] | undefined,
  resolved: ResolvedConfig,
  carry?: GlossaryCarry,
): { blocks: ContentBlock[]; warnings: ContentWarning[]; listed: boolean } {
  if (!hasGlossaryDirective(blocks)) return { blocks: blocks as ContentBlock[], warnings: [], listed: false };
  const cfg = resolved.glossary ?? DEFAULT_GLOSSARY_CONFIG;
  const entries = documentEntries(blocks, carry);
  const byId = new Map(entries.map((e) => [e.id, e]));
  const warnings: ContentWarning[] = [];
  // The pages of each entry's uses, from the outline's marks.
  const pages = new Map<string, Pages[]>();
  if (outline) {
    const tree = buildIndexTree(outline, GLOSSARY_INDEX, resolved.index.mergeRanges);
    for (const node of tree.roots) pages.set(node.text, node.locators);
  }
  const used = (id: string): boolean => pages.has(id);
  const locale = indexLocale(resolved);
  const base = collatorFor(locale, { sensitivity: 'base', numeric: true });
  const fine = collatorFor(locale, { sensitivity: 'variant', numeric: true });
  const labels = labelsFor(locale);
  const index = resolved.index;
  const seeLabel = seeLabelCase(labels.see, '. ', locale);
  const seeAlsoLabel = seeLabelCase(labels.seeAlso, '. ', locale);
  for (const e of entries) {
    for (const target of [...(e.see ?? []), ...(e.seeAlso ?? [])]) {
      if (!byId.has(target)) warnings.push({ kind: 'glossary', problem: 'seeUnknown', id: e.id, target });
    }
  }
  const listConfig = (name: string): GlossaryListConfig => cfg.lists[name] ?? {};
  const out: ContentBlock[] = [];
  let seq = 0;
  let listed = false;
  for (const block of blocks) {
    if (block.type !== 'directive' || block.directiveName !== 'glossary') { out.push(block); continue; }
    const names = listsOf(block);
    // No list named: every list but the symbols, which are set apart.
    const inList = (e: GlossaryEntry): boolean => (names ? names.has(entryList(e)) : entryList(e) !== 'symbols');
    const chosen = entries.filter((e) => inList(e) && (!cfg.onlyUsed || used(e.id)));
    const first = names ? [...names][0]! : 'main';
    const order = listConfig(first).sort ?? (first === 'symbols' ? 'definition' : 'alphabetical');
    if (order === 'alphabetical') {
      chosen.sort((a, b) => {
        const ka = sortKeyOf(a);
        const kb = sortKeyOf(b);
        return base.compare(ka, kb) || fine.compare(ka, kb);
      });
    }
    if (chosen.length === 0) continue;
    listed = true;
    const at = block.sourceStart;
    const baseBlock = { sourceStart: at, sourceEnd: block.sourceEnd, sourceMap: [] as number[] };
    const id = GLOSSARY_CONTAINER_BASE + seq++;
    out.push({ ...baseBlock, type: 'containerStart', text: '', spans: [], containerName: 'paragraphs', containerAttrs: { style: cfg.paragraphStyle ?? GLOSSARY_STYLE_ID }, containerId: id });
    for (const entry of chosen) {
      const spans = entrySpans(entry, pages.get(entry.id) ?? [], listConfig(entryList(entry)).pages !== false);
      const text = spans.map((s) => s.text).join('');
      out.push({ ...baseBlock, type: 'paragraph', text, spans, sourceMap: new Array<number>(text.length).fill(at), glossEntry: entry.id });
    }
    out.push({ ...baseBlock, type: 'containerEnd', text: '', spans: [], containerName: 'paragraphs', containerId: id });
  }
  return { blocks: out, warnings, listed };

  function entrySpans(entry: GlossaryEntry, locators: readonly Pages[], withPages: boolean): InlineSpan[] {
    // The headword is the entry's term (#1988): the list item's label in
    // the tagged PDF, a `<dfn>` in the HTML and EPUB outputs.
    const head = { id: entry.id, role: 'head' as const, n: 0 };
    const spans: InlineSpan[] = parseInlineFormatting(headwordOf(entry)).map((s) => ({ ...s, bold: cfg.boldHeadword || s.bold, links: [...(s.links ?? []), { start: 0, end: s.text.length, href: '', gloss: head }] }));
    const plain = (text: string): void => {
      if (text.length > 0) spans.push({ text, bold: false, italic: false });
    };
    const inline = (markdown: string): void => {
      for (const s of parseInlineFormatting(markdown)) spans.push(s);
    };
    const kind = entryKind(entry);
    const parts: string[] = [];
    if (kind === 'acronym' && entry.long) parts.push(entry.long);
    if (entry.description) parts.push(entry.description);
    if (kind === 'symbol' && entry.unit) parts.push(entry.unit);
    const pageText = withPages && locators.length > 0
      ? locators.map((loc) => (loc.from === loc.to || loc.fromLabel === loc.toLabel ? loc.fromLabel : `${loc.fromLabel}${index.rangeSeparator}${rangeEnd(loc.fromLabel, loc.toLabel, index.rangeFormat)}`)).join(index.locatorSeparator)
      : '';
    // The pages close the definition, before its last full stop.
    let stop = '';
    if (parts.length > 0) {
      plain(cfg.separator);
      const last = parts.length - 1;
      if (pageText && /\.$/.test(parts[last]!.trim())) {
        parts[last] = parts[last]!.trim().slice(0, -1);
        stop = '.';
      }
      parts.forEach((part, i) => {
        if (i > 0) plain(kind === 'symbol' && i === last && entry.unit ? ', ' : /[.!?]$/.test(parts[i - 1]!.trim()) ? ' ' : '. ');
        inline(part);
      });
    }
    if (pageText) {
      plain(parts.length > 0 ? cfg.pagesSeparator : cfg.separator);
      plain(pageText + stop);
    }
    const refs = (label: string, targets: readonly string[] | undefined): void => {
      const names = (targets ?? []).map((t) => byId.get(t)).filter((t): t is GlossaryEntry => t !== undefined);
      if (names.length === 0) return;
      const tail = spans[spans.length - 1]!.text.trim();
      plain(/[.!?]$/.test(tail) ? ' ' : '. ');
      spans.push({ text: label, bold: false, italic: index.see.italic });
      plain(' ');
      names.forEach((t, i) => {
        if (i > 0) plain('; ');
        inline(headwordOf(t));
      });
    };
    refs(seeLabel, entry.see);
    refs(seeAlsoLabel, entry.seeAlso);
    return spans;
  }
}

/** The paragraph style of a glossary's entries: the body face, the
 *  turnover lines hung under the headword. */
export function glossaryParagraphStyle(resolved: ResolvedConfig): ResolvedParagraphStyleConfig {
  const body = resolved.bodyText;
  return {
    id: GLOSSARY_STYLE_ID,
    name: GLOSSARY_STYLE_ID,
    fontFamily: body.fontFamily,
    fontSize: body.fontSize,
    lineHeight: body.lineHeight,
    color: body.color,
    textAlign: 'left',
    ...(body.boldColor ? { boldColor: body.boldColor } : {}),
    ...(body.italicColor ? { italicColor: body.italicColor } : {}),
    fontWeight: body.fontWeight,
    boldFontWeight: body.boldFontWeight,
    italic: false,
    smallCaps: false,
    hyphenation: body.hyphenation.enabled,
    indent: { value: 0, unit: 'em' },
    firstLineIndent: { value: 0, unit: 'em' },
    hangingIndent: { value: 1.5, unit: 'em' },
    spaceBetween: { value: 0.35, unit: 'em' },
    marginTop: { value: 0.5, unit: 'em' },
    marginBottom: { value: 0, unit: 'em' },
    snapToGrid: false,
    textTransform: 'none',
  };
}

/** The configuration with the glossary's paragraph style added. */
export function withGlossaryStyle(resolved: ResolvedConfig): ResolvedConfig {
  if (resolved.paragraphStyles.some((s) => s.id === GLOSSARY_STYLE_ID)) return resolved;
  return { ...resolved, paragraphStyles: [...resolved.paragraphStyles, glossaryParagraphStyle(resolved)] };
}
