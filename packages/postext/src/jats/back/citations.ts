// Citations in JATS (#1964): each `[@key]` an `xref ref-type="bibr"` to
// the works it cites, printing what the citation processor prints for it;
// the works themselves, in the order the list of works sets them, for
// `ref-list`. Without a citation engine the works are numbered in the
// order they are first cited.

import { bookCitationContexts, needsCitationContext, type CitationContext } from '../../citations/context.js';
import { ensureCitationEngine } from '../../citations/registry.js';
import type { BibliographyEntryOutput, CslItem } from '../../citations/types.js';
import { extractFrontmatter } from '../../parse/frontmatter.js';
import { parseInlineSnippetSpans } from '../../parse/inlineSnippet.js';
import type { ContentBlock, InlineSpan } from '../../parse/types.js';
import { resolvedLocale } from '../../pipeline/config.js';
import { citationLocale, processCitations, type ProcessedCitations } from '../../pipeline/references/citations.js';
import type { Resource } from '../../types.js';
import type { ResolvedConfig } from '../../vdt.js';
import { el, esc, type IdRegistry } from '../xml.js';

export interface JatsCitations {
  /** Whether a reference of the article has this key. */
  hasKey(key: string): boolean;
  /** The `xref` of a citation span (of the text, a caption or a note). */
  xref(span: InlineSpan): string;
  /** The works listed, in order: the item, its label and the processor's
   *  HTML when there is one. */
  works(): { item: CslItem; label?: string; html?: string }[];
  /** The XML id of a work. */
  refId(key: string): string;
  /** The processor formatted the citations. */
  formatted: boolean;
}

interface Parsed {
  input: { markdown: string };
  blocks: ContentBlock[];
}

const plainText = (spans: readonly InlineSpan[]): string => spans.map((s) => s.text).join('');

/** The article's citations (undefined: it cites nothing and lists nothing). */
export async function prepareJatsCitations(parsed: readonly Parsed[], book: ResolvedConfig, resources: readonly Resource[], ids: IdRegistry): Promise<JatsCitations | undefined> {
  const sources = parsed.map((pc) => ({ metadata: extractFrontmatter(pc.input.markdown).metadata as Record<string, unknown>, blocks: pc.blocks }));
  if (!sources.some((s) => needsCitationContext(s.blocks, s.metadata))) return undefined;
  await ensureCitationEngine();
  // The article writes the words of the resources, not those of the figures.
  const written = sources.map((s) => ({ ...s, blocks: s.blocks.map((b) => (b.figure?.words ? { ...b, figure: undefined } : b)) }));
  const contexts: CitationContext[] = bookCitationContexts(written, resources);
  const items = contexts[0]?.items ?? [];
  const byId = new Map(items.map((it) => [it.id, it]));
  const locale = resolvedLocale(book);
  const labels = new WeakMap<InlineSpan, string>();
  const keysOf = new WeakMap<InlineSpan, string[]>();
  let processedAny: ProcessedCitations | null = null;
  // Without a processor: numbers in the order of first citation.
  const order: string[] = [];
  const fallback = (keys: string[]): string => {
    for (const k of keys) if (!order.includes(k)) order.push(k);
    return `[${keys.map((k) => order.indexOf(k) + 1).join(',')}]`;
  };
  const resourceById = new Map(resources.map((r) => [r.id, r]));
  parsed.forEach((pc, i) => {
    const ctx = contexts[i]!;
    const processed = processCitations(ctx, book, citationLocale(book, locale));
    processedAny ??= processed;
    const record = (span: InlineSpan, g: number | undefined) => {
      const keys = (span.citation?.cluster.items ?? []).map((it) => it.id).filter((k) => byId.has(k));
      keysOf.set(span, keys);
      const formatted = g !== undefined ? processed?.formatted[g] : undefined;
      if (formatted) labels.set(span, plainText(formatted));
      else if (keys.length) labels.set(span, fallback(keys));
    };
    let k = 0;
    for (const b of pc.blocks) for (const span of b.spans) if (span.citation) record(span, ctx.local[k++]);
    for (const [id, at] of Object.entries(ctx.captions ?? {})) {
      const r = resourceById.get(id);
      const cites = (text: string | undefined) => parseInlineSnippetSpans(text ?? '', { citations: true }).filter((s) => s.citation);
      cites(r?.caption).forEach((s, j) => record(s, at.caption[j]));
      cites(r?.note).forEach((s, j) => record(s, at.note[j]));
    }
  });
  const processed = processedAny as ProcessedCitations | null;
  const nocite = contexts.flatMap((c) => c.nocite);
  return {
    formatted: !!processed,
    hasKey: (key) => byId.has(key),
    refId: (key) => ids.for('ref', key),
    xref(span) {
      const keys = keysOf.get(span) ?? (span.citation?.cluster.items ?? []).map((it) => it.id).filter((k) => byId.has(k));
      const text = labels.get(span) ?? (keys.length ? fallback(keys) : undefined);
      if (!keys.length || text === undefined) return esc(span.citation?.raw ?? '');
      return el('xref', { 'ref-type': 'bibr', rid: keys.map((k) => ids.for('ref', k)).join(' ') }, esc(text));
    },
    works() {
      if (processed) {
        return processed.entries.filter((e: BibliographyEntryOutput) => byId.has(e.id))
          .map((e) => ({ item: byId.get(e.id)!, ...(e.label ? { label: e.label } : {}), html: e.html }));
      }
      const all = nocite.includes('*') ? items.map((it) => it.id) : [...order, ...nocite.filter((k) => !order.includes(k) && byId.has(k))];
      return all.map((k, n) => ({ item: byId.get(k)!, ...(order.includes(k) ? { label: String(n + 1) } : {}) }));
    },
  };
}
