/**
 * The book's outline: what a `:::toc` lists. Two sources produce the same
 * shape — the parsed markdown (titles, numbers and parts known, page labels
 * not) and a laid-out document (page labels known) — so a chapter laid out
 * on its own can take the whole book's outline from its host while the
 * engine derives one from a single document by laying it out again.
 */

import type { ContentBlock, InlineSpan } from '../../parse/index.js';
import { CHIP_PLACEHOLDER, flattenTitleBreaks, withoutChips, flattenTitleBreakSpans, TITLE_BREAK_RE } from '../../parse/inlineFormatting.js';
import { collapseTitleSpaces } from '../../measure/spaces.js';
import { computeHeadingNumbering, type HeadingNumberingOptions, type HeadingTemplates } from '../../numerals/numbering.js';
import type { HeadingCounters, OutlineEntry, PostextConfig } from '../../types.js';
import type { ResolvedConfig, VDTDocument } from '../../vdt.js';
import { documentNumerals, resolvedLocale, resolveAllConfig } from '../config.js';
import { withDigits } from '../../numerals/arabicNumerals.js';
import { headingIsListed, headingIsNumbered, headingMarksFor, headingStyleOf, numberTitlesFor } from '../sections/headingStyles.js';
import { tashkilFor } from '../text/tashkil.js';
import { partMarkPages, planParts } from '../sections/parts.js';
import { withBookTitleBrackets } from '../text/annotations.js';
import { numberStatements, type StatementCounterState } from '../text/statementNumbering.js';
import { resourceEntriesByBlock, type OutlineResources } from './resourceList.js';

/** Whether the parsed content holds a `:::toc` directive. */
export function hasTocDirective(blocks: readonly ContentBlock[]): boolean {
  return blocks.some((b) => b.type === 'directive' && b.directiveName === 'toc');
}

/** Whether the parsed content holds a `:::index` directive. */
export function hasIndexDirective(blocks: readonly ContentBlock[]): boolean {
  return blocks.some((b) => b.type === 'directive' && (b.directiveName === 'index' || b.directiveName === 'glossary'));
}

/** The outline entries of a block's index marks. */
function indexMarkEntries(b: ContentBlock): OutlineEntry[] {
  if (!b.indexMarks) return [];
  return b.indexMarks.map((m): OutlineEntry => ({
    kind: 'indexMark',
    level: 0,
    title: m.path.join('!'),
    number: '',
    numbered: false,
    listed: false,
    indexMark: {
      index: m.index,
      path: m.path,
      ...(m.sort !== undefined ? { sort: m.sort } : {}),
      ...(m.yomi !== undefined ? { yomi: m.yomi } : {}),
      ...(m.rubyYomi !== undefined ? { rubyYomi: m.rubyYomi } : {}),
      ...(m.see !== undefined ? { see: m.see } : {}),
      ...(m.seeAlso !== undefined ? { seeAlso: m.seeAlso } : {}),
      ...(m.main ? { main: true } : {}),
      ...(m.range !== undefined ? { range: m.range } : {}),
      sourceStart: m.sourceStart,
    },
  }));
}

/** The outline entries of a block's anchors. */
function anchorEntries(b: ContentBlock): OutlineEntry[] {
  if (!b.anchorMarks) return [];
  return b.anchorMarks.map((m): OutlineEntry => ({
    kind: 'anchor',
    level: 0,
    title: m.text ?? '',
    number: '',
    numbered: false,
    listed: false,
    anchorId: m.anchorId,
    anchorSource: m.sourceStart,
  }));
}

/** The entries `:::toc` reads (headings and parts); a list of resources
 *  (`:::toc{of="figure"}`, #1949) reads `resourceOutline`. */
export function tocOutline(entries: readonly OutlineEntry[]): OutlineEntry[] {
  return entries.filter((e) => e.kind === 'heading' || e.kind === 'part');
}

/** The entries a cross-reference may name (#262): headings with an id and
 *  anchors. */
export function anchorOutline(entries: readonly OutlineEntry[]): OutlineEntry[] {
  return entries.filter((e) => e.anchorId !== undefined);
}

/** The entries `:::index` reads (index marks). */
export function indexOutline(entries: readonly OutlineEntry[]): OutlineEntry[] {
  return entries.filter((e) => e.kind === 'indexMark');
}

function titleSpans(blockText: string, spans: readonly InlineSpan[]): OutlineEntry['spans'] {
  const out: NonNullable<OutlineEntry['spans']> = [];
  let chipped = false;
  for (const s of flattenTitleBreakSpans(blockText, spans)) {
    // Formulas, references and chips (#1100) do not carry into the
    // contents; the space a chip stood before goes with it.
    if (s.math || s.ref) continue;
    if (s.chip) {
      chipped = true;
      continue;
    }
    let text = s.text;
    if (chipped && (out.length === 0 || /\s$/.test(out[out.length - 1]!.text))) text = text.replace(/^ /, '');
    chipped = false;
    if (text.length === 0) continue;
    const last = out[out.length - 1];
    if (last && last.bold === s.bold && last.italic === s.italic) last.text += text;
    else out.push({ text, bold: s.bold, italic: s.italic });
  }
  return out;
}

/** The heading templates of the resolved config (level → template). */
export function headingTemplatesOf(resolved: ResolvedConfig): HeadingTemplates {
  const templates: HeadingTemplates = {};
  for (const lvl of resolved.headings.levels) {
    if (lvl.numberingTemplate && lvl.numberingTemplate.length > 0) {
      templates[lvl.level as 1 | 2 | 3 | 4 | 5 | 6] = lvl.numberingTemplate;
    }
  }
  return templates;
}

/** What heading numbering takes from the resolved config beside the level
 *  templates: the document language (spelled-out counters), its digits
 *  (decimal counters) and the heading styles' own templates. */
export function headingNumberingOptions(resolved: ResolvedConfig): HeadingNumberingOptions {
  const styled = resolved.headingStyles.some((s) => s.numberingTemplate !== undefined);
  return {
    locale: resolvedLocale(resolved),
    ...(resolved.numerals ? { numerals: resolved.numerals } : {}),
    ...(styled ? { templateFor: (b: ContentBlock) => headingStyleOf(b, resolved)?.numberingTemplate } : {}),
  };
}

/**
 * The outline of parsed content: one entry per heading (every level — the
 * contents pick the levels they list) and per part, in document order,
 * without page labels. Numbers follow the level templates (or a heading
 * style's own), else the chapter ordinal for level 1, continuing from
 * `before` (the counters and chapter ordinal the preceding content left).
 */
export function computeOutline(
  blocks: readonly ContentBlock[],
  resolved: ResolvedConfig,
  before?: HeadingCounters,
  /** The equation and statement counters the preceding content left
   *  (`LayoutContinuation.statementCounters`, #530). */
  counters?: StatementCounterState,
  /** The resources and their types (#1949): each resource the content
   *  numbers joins the outline where it is first cited, for the lists of
   *  figures and tables. Without them the outline lists none. */
  resources?: OutlineResources,
): OutlineEntry[] {
  // Labelled equations and counted boxes (#530): their anchors carry the
  // number a reference prints.
  const counted = numberStatements(blocks, resolved, { ...(before ? { headings: before } : {}), ...(counters ? { counters } : {}) }).targets;
  const entries = computeOutlineEntries(blocks, resolved, before, resources ? resourceEntriesByBlock(blocks, resolved, before, resources) : undefined);
  if (counted.size === 0) return entries;
  return entries.map((e) => {
    const t = e.kind === 'anchor' && e.anchorId !== undefined ? counted.get(e.anchorId) : undefined;
    return t ? { ...e, number: t.number, numbered: true, numberLabel: t.label } : e;
  });
}

function computeOutlineEntries(
  blocks: readonly ContentBlock[],
  resolved: ResolvedConfig,
  before?: HeadingCounters,
  /** The resources' entries by the block that first cites each. */
  resourcesAt?: ReadonlyMap<number, OutlineEntry[]>,
): OutlineEntry[] {
  // Headings whose marks the configuration leaves off list plain (EF-122).
  // Arabic vowel marks out under `bodyText.tashkil` (#376), as in the
  // layout.
  blocks = numberTitlesFor(headingMarksFor(tashkilFor(blocks as ContentBlock[], resolved.bodyText.tashkil), resolved), resolved);
  const isNumbered = (b: ContentBlock) => headingIsNumbered(b, resolved);
  const { prefixes, values } = computeHeadingNumbering(
    [...blocks],
    headingTemplatesOf(resolved),
    before ? [before.h1, before.h2, before.h3, before.h4, before.h5, before.h6] : undefined,
    isNumbered,
    headingNumberingOptions(resolved),
  );
  const parts = planParts(blocks);
  const out: OutlineEntry[] = [];
  for (let i = 0; i < blocks.length; i++) {
    blockEntries(i);
    // A resource follows the block that cites it (a heading first, the
    // figure it cites under it).
    const cited = resourcesAt?.get(i);
    if (cited) out.push(...cited);
  }
  return out;

  function blockEntries(i: number): void {
    const b = blocks[i]!;
    const part = parts.byStart.get(i);
    if (b.type !== 'heading' && b.indexMarks) out.push(...indexMarkEntries(b));
    if (b.type !== 'heading' && b.anchorMarks) out.push(...anchorEntries(b));
    if (b.composedPage?.id) {
      // Empty composed pages have no inner host block for attachContainerAnchors (#2287).
      const endIdx = b.containerId !== undefined
        ? blocks.findIndex((x, k) => k > i && x.type === 'containerEnd' && x.containerId === b.containerId)
        : -1;
      const scopeEnd = endIdx >= 0 ? endIdx : blocks.length;
      const attachedInside = blocks.slice(i + 1, scopeEnd).some((x) => x.anchorMarks?.some((m) => m.anchorId === b.composedPage!.id));
      if (!attachedInside) {
        out.push({
          kind: 'anchor',
          level: 0,
          title: '',
          number: '',
          numbered: false,
          listed: false,
          anchorId: b.composedPage.id,
          anchorSource: b.sourceStart,
        });
      }
    }
    if (part) {
      out.push({
        kind: 'part',
        level: 0,
        title: part.title.replace(TITLE_BREAK_RE, ' '),
        number: part.number,
        numbered: part.number.length > 0,
        listed: true,
        ...(Object.keys(part.palette).length > 0 ? { palette: part.palette } : {}),
      });
      return;
    }
    if (b.type !== 'heading' || !b.level) return;
    const numbered = isNumbered(b);
    const prefix = prefixes[i] ?? '';
    const style = headingStyleOf(b, resolved);
    // Without a template, a chapter lists its ordinal: the level-1 counter.
    // A style whose own template is empty prints no number at all.
    const ordinal = b.level === 1 && style?.numberingTemplate !== '';
    const number = numbered ? (prefix.length > 0 ? prefix : ordinal ? withDigits(String(values[i] ?? ''), documentNumerals(resolved)) : '') : '';
    // A heading whose number is its title lists the number as the title,
    // with no number column (#401).
    if (b.numberIsTitle && number) {
      out.push({
        kind: 'heading',
        level: b.level,
        title: number,
        spans: [{ text: number, bold: false, italic: false }],
        number: '',
        ...(values[i] !== undefined ? { counter: values[i] } : {}),
        numbered,
        listed: headingIsListed(b, resolved),
        ...(style ? { styleId: style.id } : {}),
        ...(b.attrs ? { attrs: b.attrs } : {}),
        ...(b.attrs?.id ? { anchorId: b.attrs.id } : {}),
        headingSource: b.sourceStart,
      });
      if (b.indexMarks) out.push(...indexMarkEntries(b));
      if (b.anchorMarks) out.push(...anchorEntries(b));
      return;
    }
    // A book title's 《》 are text of the title where they are its mark.
    const titled = withBookTitleBrackets(b.text, b.spans, resolved.cjk);
    out.push({
      kind: 'heading',
      level: b.level,
      // No-break spaces stay: a running head or contents entry keeps them,
      // and so does the ideographic space between the halves of a Chinese
      // couplet title.
      title: collapseTitleSpaces(flattenTitleBreaks(titled.text.includes(CHIP_PLACEHOLDER) ? withoutChips(titled.text) : titled.text)).trim(),
      spans: titleSpans(titled.text, titled.spans),
      number,
      ...(numbered && values[i] !== undefined ? { counter: values[i] } : {}),
      numbered,
      listed: headingIsListed(b, resolved),
      ...(style ? { styleId: style.id } : {}),
      ...(b.attrs ? { attrs: b.attrs } : {}),
      ...(b.attrs?.id ? { anchorId: b.attrs.id } : {}),
      headingSource: b.sourceStart,
    });
    if (b.indexMarks) out.push(...indexMarkEntries(b));
    if (b.anchorMarks) out.push(...anchorEntries(b));
  }
}

/** `computeOutline` over a parsed document with a raw config. */
export function computeOutlineFor(
  blocks: readonly ContentBlock[],
  config: PostextConfig | undefined,
  before?: HeadingCounters,
  counters?: StatementCounterState,
): OutlineEntry[] {
  return computeOutline(blocks, resolveAllConfig(config), before, counters);
}

/**
 * The outline of a laid-out document: the entries `computeOutline` gives
 * for its content (`parsedOutline`, in the same order), each with the label
 * of the page it landed on. Parts come from the part pages (with
 * `parts.page: false`, the page their content starts on), headings from
 * the heading blocks; both in page order (a part page always precedes its
 * chapters).
 */
export function outlineFromDoc(doc: VDTDocument, parsedOutline: readonly OutlineEntry[]): OutlineEntry[] {
  const offset = doc.pageIndexOffset ?? 0;
  // Page (label and book index) per heading content index (first fragment
  // of a split heading).
  const headingPage = new Map<number, { pageLabel: string; pageIndex: number }>();
  // The headings written in the stories this chapter sent to another one
  // (#988), by their offset in its body: the chapter that has the page lays
  // the rest, so they hold no place in the order of the heading blocks;
  // those it laid itself are found by their source.
  const sentHeadings = new Set<number>();
  let sentOffset = 0;
  for (const jump of doc.pendingJumps ?? []) {
    if (jump.chapter !== undefined) continue;
    sentOffset = jump.bodyOffset;
    for (const block of jump.blocks) if (block.type === 'heading') sentHeadings.add(block.sourceStart);
  }
  const sentPage = new Map<number, { pageLabel: string; pageIndex: number }>();
  for (const b of doc.blocks) {
    if (b.type !== 'heading' || b.contentIndex === undefined || b.pageIndex < 0) continue;
    // A heading of a story that came in is its sender's (#988).
    if (b.sourceChapter !== undefined) continue;
    if (headingPage.has(b.contentIndex)) continue;
    const where = { pageLabel: doc.pages[b.pageIndex]?.pageLabel ?? '', pageIndex: offset + b.pageIndex };
    if (b.sourceStart !== undefined && sentHeadings.has(b.sourceStart - sentOffset)) {
      if (!sentPage.has(b.sourceStart - sentOffset)) sentPage.set(b.sourceStart - sentOffset, where);
      continue;
    }
    headingPage.set(b.contentIndex, where);
  }
  const partPages: ({ pageLabel: string; pageIndex: number } | undefined)[] = [];
  for (const page of doc.pages) if (page.partInfo) partPages.push({ pageLabel: page.pageLabel, pageIndex: offset + page.index });
  // Parts set without a divider page (`parts.page: false`, a fence's
  // `page=false`) point at the
  // page their content starts on — the one their running heads switch on.
  if (doc.partMarks && doc.partMarks.length > 0) {
    for (const index of partMarkPages(doc)) {
      const page = index !== undefined ? doc.pages[index] : undefined;
      partPages.push(page ? { pageLabel: page.pageLabel, pageIndex: offset + page.index } : undefined);
    }
  }
  const headingIndices = [...headingPage.keys()].sort((a, b) => a - b);
  // Index marks: the page the build found for each (`doc.indexMarks`).
  const markPage = new Map<number, number>();
  for (const m of doc.indexMarks ?? []) markPage.set(m.sourceStart, m.pageIndex);
  // Anchors: the page the build found for each (`doc.anchors`).
  const anchorPage = new Map<number, number>();
  // (An anchor written in a story that came in is its sender's, #988.)
  for (const a of doc.anchors ?? []) if (a.sourceStart !== undefined && a.chapter === undefined) anchorPage.set(a.sourceStart, a.pageIndex);
  // Resources (#1949): the page of the first block placed of each, in the
  // flow or floated.
  const resourcePage = new Map<string, number>();
  if (parsedOutline.some((e) => e.kind === 'resource')) {
    const seat = (b: VDTDocument['blocks'][number]): void => {
      const id = b.resourceBlock?.resource.id;
      if (id === undefined || b.pageIndex < 0 || b.sourceChapter !== undefined) return;
      const prev = resourcePage.get(id);
      if (prev === undefined || b.pageIndex < prev) resourcePage.set(id, b.pageIndex);
    };
    for (const b of doc.blocks) seat(b);
    for (const page of doc.pages) for (const b of page.floats ?? []) seat(b);
  }
  let h = 0;
  let p = 0;
  return parsedOutline.map((entry) => {
    if (entry.kind === 'resource') {
      const local = entry.resource ? resourcePage.get(entry.resource.id) : undefined;
      const page = local !== undefined ? doc.pages[local] : undefined;
      return page ? { ...entry, pageLabel: page.pageLabel, pageIndex: offset + page.index } : { ...entry };
    }
    // The exercises' entries (#1229) hold no page.
    if (entry.kind === 'exercise') return { ...entry };
    if (entry.kind === 'indexMark') {
      const local = entry.indexMark ? markPage.get(entry.indexMark.sourceStart) : undefined;
      const page = local !== undefined ? doc.pages[local] : undefined;
      return page
        ? { ...entry, pageLabel: page.pageLabel, pageIndex: offset + page.index, pageFormat: page.pageNumberFormat }
        : { ...entry };
    }
    if (entry.kind === 'anchor') {
      const local = entry.anchorSource !== undefined ? anchorPage.get(entry.anchorSource) : undefined;
      const page = local !== undefined ? doc.pages[local] : undefined;
      return page ? { ...entry, pageLabel: page.pageLabel, pageIndex: offset + page.index } : { ...entry };
    }
    if (entry.kind === 'part') {
      const page = partPages[p++];
      return page !== undefined ? { ...entry, ...page } : { ...entry };
    }
    if (entry.headingSource !== undefined && sentHeadings.has(entry.headingSource)) {
      const placed = sentPage.get(entry.headingSource);
      return placed !== undefined ? { ...entry, ...placed } : { ...entry };
    }
    const idx = headingIndices[h++];
    const page = idx !== undefined ? headingPage.get(idx) : undefined;
    return page !== undefined ? { ...entry, ...page } : { ...entry };
  });
}

const FIELD_SEP = '';

function indexMarkKey(m: NonNullable<OutlineEntry['indexMark']>): string {
  return [m.index, m.path.join(FIELD_SEP), m.sort ?? '', m.see ?? '', m.seeAlso ?? '', m.main ? 1 : 0, m.range ?? '', m.sourceStart, m.yomi ?? '', m.rubyYomi ?? ''].join(FIELD_SEP);
}

/** A stable fingerprint of an outline — what a contents page depends on. */
export function outlineKey(entries: readonly OutlineEntry[] | undefined): string {
  if (!entries) return '';
  return entries.map((e) => [
    e.kind, e.level, e.number, e.title, e.numbered ? 1 : 0, e.listed ? 1 : 0, e.styleId ?? '', e.pageLabel ?? '?', e.pageIndex ?? '?',
    e.attrs ? Object.entries(e.attrs).sort().map(([k, v]) => `${k}=${v}`).join(';') : '',
    e.palette ? Object.entries(e.palette).sort().map(([k, v]) => `${k}=${v}`).join(';') : '',
    e.spans ? e.spans.map((s) => `${s.bold ? 'b' : ''}${s.italic ? 'i' : ''}:${s.text}`).join(FIELD_SEP) : '',
    e.pageFormat ?? '',
    e.indexMark ? indexMarkKey(e.indexMark) : '',
    e.anchorId ?? '',
    e.anchorSource ?? '',
    e.numberLabel ?? '',
    e.exercise ? JSON.stringify(e.exercise) : '',
    e.resource ? [e.resource.id, e.resource.typeId, e.resource.prefix, e.resource.short ? e.resource.short.spans.map((s) => `${s.bold ? 'b' : ''}${s.italic ? 'i' : ''}:${s.text}`).join(FIELD_SEP) : ''].join(FIELD_SEP) : '',
  ].join('|')).join('\n');
}

export function sameOutline(a: readonly OutlineEntry[] | undefined, b: readonly OutlineEntry[] | undefined): boolean {
  return outlineKey(a) === outlineKey(b);
}
