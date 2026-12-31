// Join runs of chapter styles for clients that request one VDT. Both
// hosts use this adapter. Each chapter is composed by the supplied layout.
import type { PostextContent, PostextConfig, LayoutContinuation, OutlineEntry } from '../../types.js';
import { parseMarkdownMemo, type ContentBlock } from '../../parse/index.js';
import type { VDTDocument, ResolvedConfig } from '../../vdt.js';
import { extractFrontmatter } from '../../parse/frontmatter.js';
import { nameExerciseAnchors, exerciseOutline } from '../../exercises/build.js';
import { hasExercises } from '../../exercises/model.js';
import { resolveAllConfig } from '../config.js';
import { hasAnchorRefs } from '../references/crossRefs.js';
import { hasTocDirective, hasIndexDirective, outlineFromDoc, sameOutline, computeOutline } from '../contents/outline.js';
import { outlineResourcesOf, type OutlineResources } from '../contents/resourceList.js';
import { notesAsPrinted } from '../references/footnotes.js';
import { codeParseOptions } from '../code/codeBlocks.js';
import { drainPasses } from '../columns/bandCaps.js';
import { chapterConfig } from '../../defaults/chapterStyles.js';
import { mergeRunDocuments, nextRunContinuation, runSource, type ChapterRun } from './bookChapters.js';
import { continuationAfter } from '../continuation.js';

/** Passes a document printing its own contents gets at most, beyond the
 *  first, for the page labels it prints to settle. */
export const MAX_TOC_ROUNDS = 3;

/** A whole book whose chapters are set in more than one style: each run
 *  of chapters of one style laid out in it, after the runs before it, and
 *  the documents joined (`bookChapters.ts`). A book printing its contents
 *  or its index is laid out again while the page labels they print move. */
export function* buildChapterRuns(
  content: PostextContent,
  book: PostextConfig,
  runs: readonly ChapterRun[],
  layOut: (content: PostextContent, config: PostextConfig) => Generator<void, VDTDocument, void>,
): Generator<void, VDTDocument, void> {
  const resolved = resolveAllConfig(chapterConfig(book, runs[0]!.style));
  const parsed = parseMarkdownMemo(extractFrontmatter(content.markdown).content, codeParseOptions(resolved, undefined, content.continuation?.glossary));
  const lists = content.outline === undefined && (hasTocDirective(parsed) || hasIndexDirective(parsed) || hasAnchorRefs(parsed, new Set((content.resources ?? []).map((r) => r.id))));
  let outline = lists ? ownOutline(parsed, resolved, content.continuation, outlineResourcesOf(book, content.resources, content.continuation)) : content.outline;
  // The runs are laid out without the editing option (`editing`): each
  // one's source is the book's with the other chapters blanked, and their
  // blank lines are no empty paragraphs.
  const { chapters: _chapters, editing: _editing, ...rest } = content;
  void _chapters;
  void _editing;
  for (let round = 0; ; round++) {
    const docs: VDTDocument[] = [];
    let continuation = content.continuation;
    for (const run of runs) {
      const config = chapterConfig(book, run.style);
      const markdown = runSource(content.markdown, run);
      // The stories sent to the book arrive at its first run: the
      // continuation of a later one carries none (`nextRunContinuation`).
      const sent = continuation;
      const doc = yield* layOut({ ...rest, markdown, ...(docs[0] ? { metadata: docs[0].metadata } : {}), ...(outline ? { outline } : {}), ...(sent ? { continuation: sent } : {}) }, config);
      docs.push(doc);
      continuation = nextRunContinuation(doc, continuationAfter({ markdown, ...(content.resources ? { resources: content.resources } : {}) }, config, sent, doc), content);
    }
    const doc = mergeRunDocuments(docs);
    if (!lists || round >= MAX_TOC_ROUNDS) return doc;
    const after = outlineFromDoc(doc, outline!);
    if (sameOutline(after, outline!)) return doc;
    outline = after;
  }
}

/** {@link buildChapterRuns} with each run laid out by `layOut`, whole: the
 *  native engine's (#2805). */
export function layOutChapterRuns(content: PostextContent, book: PostextConfig, runs: readonly ChapterRun[], layOut: (content: PostextContent, config: PostextConfig) => VDTDocument): VDTDocument {
  return drainPasses(buildChapterRuns(content, book, runs, function* (part, config) { return layOut(part, config); }));
}

/** A document's own outline, its exercises' anchors named as a reference
 *  prints them ("Exercise 3", #1225). */
export function ownOutline(parsed: readonly ContentBlock[], resolved: ResolvedConfig, continuation: LayoutContinuation | undefined, resources?: OutlineResources): OutlineEntry[] {
  const outline = computeOutline(notesAsPrinted(parsed, resolved.footnotes.placement), resolved, continuation?.headings, continuation?.statementCounters, resources);
  return hasExercises(parsed) ? nameExerciseAnchors(outline, exerciseOutline(parsed, resolved, continuation).records) : outline;
}
