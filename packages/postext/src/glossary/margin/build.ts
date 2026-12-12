// The build's step for the margin definitions (#1989): after the passes,
// each chosen use gets its note beside its line; the uses the margin has
// no room for are, with `fallback: 'footnote'`, set as footnotes of the
// use by one more build of the document, and every one of them is
// reported (`glossaryMarginUnplaced`).

import type { PostextContent } from '../../types.js';
import type { ContentWarning, ResolvedConfig, VDTDocument } from '../../vdt.js';
import type { ResolvedGlossaryMarginConfig } from '../../types/structure/glossary.js';
import { parseMarkdownMemo } from '../../parse/index.js';
import { extractFrontmatter } from '../../parse/frontmatter.js';
import { codeParseOptions } from '../../pipeline/code/codeBlocks.js';
import { beforeMarks, settleMoves } from '../../pipeline/build/passMade.js';
import { marginUses, type MarginUse } from './select.js';
import { placeMarginNotes, usePages, type MarginUnplaced } from './place.js';

/** The margin settings of a document that sets its definitions there. */
export function glossaryMarginOf(resolved: ResolvedConfig): ResolvedGlossaryMarginConfig | undefined {
  const margin = resolved.glossary?.margin;
  return margin?.enabled ? margin : undefined;
}

/** The warnings of the notes a document could not set. */
export const glossaryMarginWarnings = new WeakMap<VDTDocument, ContentWarning[]>();

/** The uses of `content` that get a margin note. */
function usesOf(doc: VDTDocument, content: PostextContent, margin: ResolvedGlossaryMarginConfig): MarginUse[] {
  if (!content.markdown.includes(':gls') && !content.markdown.includes(':Gls')) return [];
  const { content: body, contentOffset } = extractFrontmatter(content.markdown);
  const carry = content.continuation?.glossary;
  const blocks = parseMarkdownMemo(body, codeParseOptions(doc.config, content.editing, carry));
  return marginUses(blocks, contentOffset, margin, carry, doc.config.glossary?.firstUse.scope === 'book');
}

function warningOf(u: MarginUnplaced, handling: 'footnote' | 'dropped', pageIndex: number | undefined): ContentWarning {
  return {
    kind: 'glossaryMarginUnplaced',
    id: u.use.id,
    reason: u.reason,
    handling,
    sourceStart: u.use.sourceStart,
    sourceEnd: u.use.sourceEnd,
    ...(pageIndex !== undefined ? { pageIndex } : {}),
  };
}

/** Set the notes of `doc` (laid out from `content`), and report the ones
 *  left out. */
export function placeGlossaryMargin(doc: VDTDocument, content: PostextContent): MarginUnplaced[] {
  const margin = glossaryMarginOf(doc.config);
  if (!margin) return [];
  return placeMarginNotes(doc, usesOf(doc, content, margin), margin);
}

/**
 * `doc` with its margin definitions. With `fallback: 'footnote'` and
 * `rebuild` given, the uses whose note found no room are set as footnotes
 * by laying the document out again (`rebuild`, the content carrying them
 * in `continuation.glossary.marginFootnotes`), and the notes are set on
 * that layout. A use the second layout leaves no room for either is left
 * out. The pages `rebuild` gives have their moves settled here, as the
 * first layout's had.
 */
export function* withGlossaryMargin(
  doc: VDTDocument,
  content: PostextContent,
  rebuild?: (content: PostextContent) => Generator<void, VDTDocument, void>,
): Generator<void, VDTDocument, void> {
  const margin = glossaryMarginOf(doc.config);
  if (!margin) return doc;
  const first = placeGlossaryMargin(doc, content);
  if (first.length === 0) return doc;
  if (margin.fallback !== 'footnote' || !rebuild) {
    glossaryMarginWarnings.set(doc, first.map((u) => warningOf(u, 'dropped', u.pageIndex)));
    return doc;
  }
  const carry = content.continuation?.glossary;
  const next: PostextContent = {
    ...content,
    continuation: { ...content.continuation, glossary: { ...carry, marginFootnotes: [...(carry?.marginFootnotes ?? []), ...first.map((u) => u.use.key)] } },
  };
  const again = yield* rebuild(next);
  beforeMarks(again.pages);
  settleMoves(again.pages);
  const rest = placeGlossaryMargin(again, next);
  // The footnoted uses on the pages of the second layout.
  const pages = usePages(again, first.map((u) => u.use));
  glossaryMarginWarnings.set(again, [
    ...first.map((u) => warningOf(u, 'footnote', pages.get(u.use.key) ?? u.pageIndex)),
    ...rest.map((u) => warningOf(u, 'dropped', u.pageIndex)),
  ]);
  return again;
}
