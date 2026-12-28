/**
 * Lists of numbered resources (#1949): a list of figures, a list of
 * tables, a list of any resource type, printed by `:::toc{of="figure"}`.
 *
 * Every resource a document numbers joins its outline as an entry of kind
 * `'resource'`, at the block that first cites it (where its number is
 * counted), with its number and its caption: a chapter laid out on its own
 * takes the whole book's entries from its host as it takes the headings,
 * and the page each figure landed on (`outlineFromDoc`) is the page of its
 * first placed block, never the citing page.
 */

import type { ResolvedQuotePairs } from '../../types/text/typography.js';
import type { ContentBlock, InlineSpan } from '../../parse/index.js';
import { parseInlineSnippetSpans } from '../../parse/inlineSnippet.js';
import { BREAK_PLACEHOLDER } from '../../parse/inlineFormatting/breaks.js';
import { REF_PLACEHOLDER } from '../../parse/inlineFormatting/crossRefs.js';
import type { HeadingCounters, LayoutContinuation, OutlineEntry, PostextConfig, Resource, ResourceType } from '../../types.js';
import { effectiveResourceTypes } from '../../defaults/resources/resourceTypes.js';
import type { ContentWarning, ResolvedConfig } from '../../vdt.js';
import { resolvedLocale } from '../config.js';
import { resourceRefId } from '../references/crossRefs.js';
import { computeHeadingContext, computeResourceNumberingState, type ResourceNumberingStart } from '../resources/resourceNumbering.js';
import { withFigureWords } from '../resources/figureWords.js';
import { headingIsNumbered } from '../sections/headingStyles.js';

/** What the outline needs to list a document's resources: the resources
 *  and their types, and what the content before it numbered already
 *  (`LayoutContinuation.resourceCounters` / `resourceNumbers`). */
export interface OutlineResources {
  resources: readonly Resource[];
  types: readonly ResourceType[];
  start?: ResourceNumberingStart;
}

/** {@link OutlineResources} of a document's resources under `config`,
 *  numbered on from what `continuation` numbered; undefined without
 *  resources. */
export function outlineResourcesOf(
  config: PostextConfig | undefined,
  resources: readonly Resource[] | undefined,
  continuation: Pick<LayoutContinuation, 'resourceCounters' | 'resourceNumbers'> | undefined,
): OutlineResources | undefined {
  if (!resources || resources.length === 0) return undefined;
  return {
    resources,
    types: effectiveResourceTypes(config, resources),
    ...(continuation ? { start: { counters: continuation.resourceCounters, numbered: continuation.resourceNumbers } } : {}),
  };
}

type PlainSpan = { text: string; bold: boolean; italic: boolean };

/** The runs of a caption (inline Markdown) as a list prints them: text in
 *  its weight and slope; a reference as the label it prints, a formula as
 *  its TeX, a chip as its words; a line break as a space; citations,
 *  notes, swatches and icons left out. `label` names a cited resource. */
export function captionRuns(caption: string, label: (id: string) => string | undefined, quotes?: ResolvedQuotePairs): PlainSpan[] {
  const out: PlainSpan[] = [];
  const push = (text: string, bold: boolean, italic: boolean): void => {
    if (text.length === 0) return;
    const last = out[out.length - 1];
    if (last && last.bold === bold && last.italic === italic) last.text += text;
    else out.push({ text, bold, italic });
  };
  for (const s of parseInlineSnippetSpans(caption, { citations: true, quotes })) {
    if (s.citation || s.footnote || s.swatch) continue;
    if (s.ref) {
      push(s.ref.text ?? label(s.ref.resourceId) ?? '', s.bold, s.italic);
      continue;
    }
    if (s.math) {
      push(s.math.tex, s.bold, s.italic);
      continue;
    }
    if (s.chip) {
      push(s.chip.spans.map((c: InlineSpan) => c.text).join(''), s.bold, s.italic);
      continue;
    }
    push(s.text.split(BREAK_PLACEHOLDER).join(' ').split(REF_PLACEHOLDER).join(''), s.bold, s.italic);
  }
  // Runs of spaces (a line break beside a space) fold into one; the ends
  // are trimmed.
  for (const run of out) run.text = run.text.replace(/\s{2,}/gu, ' ');
  if (out.length > 0) out[0]!.text = out[0]!.text.trimStart();
  if (out.length > 0) out[out.length - 1]!.text = out[out.length - 1]!.text.trimEnd();
  return out.filter((r) => r.text.length > 0);
}

const plainOf = (runs: readonly PlainSpan[]): string => runs.map((r) => r.text).join('');

/** Where a caption's first sentence ends, in its plain text: after a `?`
 *  or `!` (kept), before a `.` (dropped), each followed by a space or the
 *  end; after a full-width stop `。！？` (the `。` dropped). Undefined when
 *  the caption is one sentence. */
function firstSentenceEnd(text: string): number | undefined {
  // A stop before a no-break space ("Fig.\u00a03") ends no sentence.
  const m = /([.!?…])(?=[^\S\u00a0\u202f])|([。！？])/u.exec(text);
  if (!m) return undefined;
  const stop = m[1] ?? m[2]!;
  const end = stop === '.' || stop === '。' ? m.index : m.index + stop.length;
  return end > 0 && end < text.trimEnd().length ? end : undefined;
}

/** The runs of a caption's first sentence (`toc.lists.<type>.caption:
 *  'sentence'`); the runs as they are when the caption is one sentence. */
export function firstSentenceRuns(runs: readonly PlainSpan[]): PlainSpan[] {
  const end = firstSentenceEnd(plainOf(runs));
  if (end === undefined) return runs.map((r) => ({ ...r }));
  const out: PlainSpan[] = [];
  let at = 0;
  for (const run of runs) {
    if (at >= end) break;
    const take = run.text.slice(0, end - at);
    at += run.text.length;
    if (take.length > 0) out.push({ ...run, text: take });
  }
  if (out.length > 0) out[out.length - 1]!.text = out[out.length - 1]!.text.trimEnd();
  return out;
}

/**
 * The outline entries of the resources `blocks` number, by the index of
 * the block that first cites each (where its number is counted): its
 * number (as its type's template prints it), its type and prefix, and its
 * caption (the `:::figure`'s own words first) with its short form. The
 * resources numbered by the content before (`src.start`) are that
 * content's entries and are left out.
 */
export function resourceEntriesByBlock(
  blocks: readonly ContentBlock[],
  resolved: ResolvedConfig,
  before: HeadingCounters | undefined,
  src: OutlineResources,
): Map<number, OutlineEntry[]> {
  const out = new Map<number, OutlineEntry[]>();
  if (src.resources.length === 0) return out;
  const resources = withFigureWords(src.resources, blocks);
  const byId = new Map(resources.map((r) => [r.id, r]));
  const typeById = new Map(src.types.map((t) => [t.id, t]));
  const isNumbered = (b: ContentBlock) => headingIsNumbered(b, resolved);
  const headings = computeHeadingContext(blocks as ContentBlock[], before, isNumbered);
  const { map } = computeResourceNumberingState(
    blocks as ContentBlock[], [...src.types], resources, headings, src.start, resolved.numerals, resolvedLocale(resolved),
  );
  const inherited = new Set(Object.keys(src.start?.numbered ?? {}));
  /** What a reference to a resource prints in a caption: its short label
   *  and number ("Fig. 1.2"). */
  const label = (id: string): string | undefined => {
    const target = byId.get(resourceRefId(id, (x) => byId.has(x)));
    const entry = target ? map[target.id] : undefined;
    const type = target ? typeById.get(target.typeId) : undefined;
    if (!entry || !type) return undefined;
    return entry.number ? `${type.shortLabel} ${entry.number}` : type.shortLabel;
  };
  const seen = new Set<string>();
  const add = (rawId: string, at: number): void => {
    const id = resourceRefId(rawId, (x) => byId.has(x));
    if (seen.has(id) || inherited.has(id)) return;
    seen.add(id);
    const resource = byId.get(id);
    const numbering = map[id];
    const type = resource ? typeById.get(resource.typeId) : undefined;
    if (!resource || !numbering || !type) return;
    const runs = resource.caption ? captionRuns(resource.caption, label, resolved.typography?.quotes) : [];
    const shortRuns = resource.listCaption !== undefined ? captionRuns(resource.listCaption, label, resolved.typography?.quotes) : undefined;
    const entry: OutlineEntry = {
      kind: 'resource',
      level: 0,
      title: plainOf(runs),
      spans: runs,
      number: numbering.number,
      numbered: numbering.number.length > 0,
      listed: false,
      resource: {
        id,
        typeId: type.id,
        prefix: type.captionPrefix,
        ...(shortRuns ? { short: { title: plainOf(shortRuns), spans: shortRuns } } : {}),
      },
    };
    const list = out.get(at);
    if (list) list.push(entry);
    else out.set(at, [entry]);
  };
  for (let i = 0; i < blocks.length; i++) {
    const b = blocks[i]!;
    if (b.footnoteDef !== undefined) continue;
    if (b.type === 'resourceBlock' && b.resourceId) add(b.resourceId, i);
    for (const span of b.spans) if (span.ref?.resourceId) add(span.ref.resourceId, i);
  }
  return out;
}

/** The entries `:::toc{of="…"}` reads: the resources of the types in
 *  `types` (every type when undefined), in book order. */
export function resourceOutline(entries: readonly OutlineEntry[], types?: ReadonlySet<string>): OutlineEntry[] {
  return entries.filter((e) => e.kind === 'resource' && e.resource !== undefined && (!types || types.has(e.resource.typeId)));
}

/** The resource types a `:::toc{of="figure,table"}` lists, in the order
 *  written; undefined when the directive lists headings (no `of`). */
export function parseTocOfAttr(value: string | undefined): string[] | undefined {
  if (value === undefined) return undefined;
  const types = value.split(/[,\s]+/u).map((t) => t.trim()).filter((t) => t.length > 0);
  return types.length > 0 ? [...new Set(types)] : undefined;
}

/** Whether the parsed content prints a list of resources. */
export function hasResourceList(blocks: readonly ContentBlock[]): boolean {
  return blocks.some((b) => b.type === 'directive' && b.directiveName === 'toc' && parseTocOfAttr(b.directiveAttrs?.of) !== undefined);
}

/** The warnings of the lists `blocks` print (#1949): a listed resource
 *  with no caption (`listCaptionMissing`), a short caption longer than the
 *  caption (`listCaptionLonger`); each once, at the first list that prints
 *  it. */
export function resourceListWarnings(blocks: readonly ContentBlock[], outline: readonly OutlineEntry[] | undefined): ContentWarning[] {
  if (!outline) return [];
  const out: ContentWarning[] = [];
  const seen = new Set<string>();
  for (const b of blocks) {
    if (b.type !== 'directive' || b.directiveName !== 'toc') continue;
    const types = parseTocOfAttr(b.directiveAttrs?.of);
    if (!types) continue;
    for (const e of resourceOutline(outline, new Set(types))) {
      const r = e.resource!;
      const at = { sourceStart: b.sourceStart, sourceEnd: b.sourceEnd };
      if (e.title.length === 0 && !r.short?.title) {
        if (!seen.has(`m${r.id}`)) out.push({ kind: 'listCaptionMissing', resourceId: r.id, typeId: r.typeId, ...at });
        seen.add(`m${r.id}`);
      } else if (r.short && e.title.length > 0 && [...r.short.title].length > [...e.title].length) {
        if (!seen.has(`l${r.id}`)) out.push({ kind: 'listCaptionLonger', resourceId: r.id, typeId: r.typeId, ...at });
        seen.add(`l${r.id}`);
      }
    }
  }
  return out;
}
