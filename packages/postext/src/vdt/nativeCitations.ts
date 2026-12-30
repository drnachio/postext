// An application can register an independent processor. Only it can
// choose the words of its citations. Send its formatted runs, never its
// callbacks or HTML, with the same book context used by Rust.
import { bookCitationContexts, chapterMayHaveCitation, citationSourceOf, needsCitationContext } from '../citations/context.js';
import { htmlToSpans } from '../citations/html.js';
import { citationEngine } from '../citations/registry.js';
import type { BibliographyEntryOutput } from '../citations/types.js';
import { codeParseOptions } from '../pipeline/code/codeBlocks.js';
import { resolveAllConfig, resolvedLocale } from '../pipeline/config.js';
import { narrativeName } from '../pipeline/references/citations/markers.js';
import { citationLocale, processCitations } from '../pipeline/references/citations/process.js';
import type { PostextConfig, PostextContent } from '../types.js';

function entries(rows: readonly BibliographyEntryOutput[]) {
  return rows.map(({ id, html, label }) => ({ id, body: htmlToSpans(html), label: label ? htmlToSpans(label) : undefined }));
}

export function nativeCitations(content: PostextContent, config?: PostextConfig) {
  const engine = citationEngine();
  let context = content.citations;
  if (!engine || engine.nativeCatalog || (!context && !chapterMayHaveCitation(content.markdown))) return context;
  const settings = resolveAllConfig(config);
  if (!context) {
    const source = citationSourceOf(content.markdown, codeParseOptions(settings, content.editing));
    if (!needsCitationContext(source.blocks, source.metadata)) return;
    context = bookCitationContexts([source], content.resources)[0];
  }
  if (!context?.items.length) return context;
  const locale = citationLocale(settings, resolvedLocale(settings));
  const result = processCitations(context, settings, locale);
  if (!result) throw new Error('postext: the registered citation processor could not format this document');
  const { processor, formatted, numbered, hangingIndent, labelColumn, chapterEntries } = result;
  const note = processor.kind === 'note';
  const byId = new Map(context.items.map(item => [item.id, item]));
  const narrative = note ? context.clusters.map(cluster => cluster.mode === 'narrative'
    ? cluster.items.map(it => narrativeName(byId.get(it.id), locale, processor.terms)).filter(Boolean).join('; ')
    : undefined) : undefined;
  return {
    ...context,
    supplied: {
      note, numbered, narrative, hangingIndent, labelColumn, citations: formatted,
      entries: entries(result.entries), numbers: [...processor.citationNumbers()],
      sections: chapterEntries && Array.from(chapterEntries, ([i, rows]) => [i, entries(rows)]),
    },
  };
}
