// The build's drivers: the entry points (sync, async, generator) and the
// rounds of passes for contents labels, citing-page floats and footnote
// numbers (#1276: split out of build.ts).
import type { PostextContent, PostextConfig, LayoutContinuation, OutlineEntry } from '../../types.js';
import { parseMarkdownMemo, type ContentBlock } from '../../parse/index.js';
import type { VDTDocument, VDTBlock, ContentWarning, ResolvedConfig } from '../../vdt.js';
import { figureLabelWarnings } from '../../composed/labels.js';
import { pageIdentityWarnings } from '../../composed/identity/pageIdentity.js';
import { extractFrontmatter } from '../../parse/frontmatter.js';
import { buildConfigWarnings } from './configWarnings.js';
import type { MeasurementCache } from '../../measure/index.js';
import { markTurnedBoxes, nameExerciseAnchors, exerciseOutline } from '../../exercises/build.js';
import { hasExercises } from '../../exercises/model.js';
import { validateConfigCache, resolveAllConfig } from '../config.js';
import { resolveDebugConfig } from '../../defaults/output/debug.js';
import { defaultFontSet, fontFallbacks, documentFontFaces, faceRequestKey } from '../../fonts/faces.js';
import { glyphFallbacks, glyphSourcesReady, readDocumentTexts, scanDocumentGlyphFallbacks } from '../../fonts/glyphFallback.js';
import { glyphFallbackPlaces } from '../../fonts/glyphPlaces.js';
import { syncFontSet } from '../../fonts/fontSet.js';
import { hasAnchorRefs, printsAnchorPages, anchorTargetsOf } from '../references/crossRefs.js';
import { anchorOutline, hasTocDirective, hasIndexDirective, outlineFromDoc, sameOutline, computeOutline } from '../contents/outline.js';
import { outlineResourcesOf, type OutlineResources } from '../contents/resourceList.js';
import { comicPageLayoutWarnings } from '../../comics/layoutPage.js';
import { notesAsPrinted, numberFootnotesByPlacement, footnoteFormatOf, sameFootnoteNumbers } from '../references/footnotes.js';
import { codeParseOptions } from '../code/codeBlocks.js';
import { codeOverflowWarnings } from '../code/codeLines.js';
import { exerciseOverflowWarnings } from '../../exercises/overflow.js';
import { lineNumberWarnings } from '../text/lineNumbers.js';
import { connectorAnchorUnknownWarnings, pageFurnitureWarnings, decorationOverlapWarnings } from '../pages/headerFooter.js';
import { drainPasses } from '../columns/bandCaps.js';
import { collectContentWarnings, locateContentWarnings, cjkLooseLineWarnings, raggedLineWarnings, stackWarnings, spaceBreakWarnings, hyphenRuleWarnings, wordOverflowWarnings, designTruncationWarnings, imageSliceWarnings } from '../contentWarnings.js';
import { annotateDocument } from '../../marks/cjkMarks.js';
import { annotateArabicMarks } from '../../marks/arabicMarks.js';
import { overlineEmphasis } from '../../marks/emphasisOverline.js';
import { strikeDocument, hasGivenStrike } from '../../marks/strikethrough.js';
import { colorCharacterStyles } from '../../marks/characterStyles.js';
import { highlightDocument, textLineGroups } from '../../marks/highlightMarks.js';
import { markLineDocument } from '../../marks/markLines.js';
import { underlineDocumentLinks } from '../../marks/linkUnderline.js';
import { buildDocumentBalanced } from './balanced.js';
import { withIndexMarks } from './pageMarks.js';
import { type CitingPageSlot, type BuildDocumentOptions, BuildCancelledError } from './passTypes.js';
import { indexWarnings, joiningSpacingWarnings, dropCapWarningsByDoc, floatShrinkWarningsByDoc, textWrapWarningsByDoc, compositionWarningsByDoc, composedWarningsByDoc, afterTextWarnings, unplacedByDoc } from './warnings.js';
import { chapterConfig, chapterConfigOf } from '../../defaults/chapterStyles.js';
import { numberingConfigOf } from '../../defaults/resources/numberingScope.js';
import { chapterRuns, mergeRunDocuments, nextRunContinuation, runSource, type ChapterRun } from './bookChapters.js';
import { continuationAfter } from '../continuation.js';
import { perfLap } from '../../util/perfTap.js';
import { gfmContent } from '../resources/gfmResources.js';
import { hyphenationFallbackWarnings } from '../contentWarnings/hyphenationWarnings.js';
import { abandonLayoutTapes, beginLayoutTapes, forgetLayoutTapes, noteTapedPages, retryLayoutTapes, tapesRest } from './passReuse.js';
import { afterMarks, beforeMarks, PageWithoutMarks, settleMoves } from './passMade.js';
import { glossaryMarginOf, glossaryMarginWarnings, withGlossaryMargin } from '../../glossary/margin/build.js';
import { contentNeedsWordLists, loadContentWordLists } from '../../measure/wordLists/index.js';

/** Passes a document printing its own contents gets at most, beyond the
 *  first, for the page labels it prints to settle. */
const MAX_TOC_ROUNDS = 3;

/** Rounds of proposals for floats heading their citing page (#633), each a
 *  placement pass, before the band caps run. */
export const MAX_CITING_PAGE_ROUNDS = 3;

/** The floats heading their citing page a build has settled so far (#633):
 *  the slots kept and the floats refused for good. */
export interface CitingPageState {
  hints: Map<string, CitingPageSlot>;
  refused: Set<string>;
}

/** Lay out content into a document of pages, to paint with any of the
 *  backends. */
export function buildDocument(
  content: PostextContent,
  config?: PostextConfig,
  cache?: MeasurementCache,
  options?: BuildDocumentOptions,
): VDTDocument {
  return drainPasses(buildDocumentGen(content, config, cache, options));
}

/** Let the event loop turn: `scheduler.yield()` where it exists, else a
 *  message-channel hop (a `setTimeout(0)` is clamped to 4 ms once nested). */
export function yieldToEventLoop(): Promise<void> {
  const scheduler = (globalThis as { scheduler?: { yield?: () => Promise<void> } }).scheduler;
  return scheduler?.yield ? scheduler.yield() : nextTask();
}

/** Let what already waits in the event loop go first, messages too. */
export function nextTask(): Promise<void> {
  if (typeof MessageChannel !== 'undefined') {
    return new Promise((resolve) => {
      const channel = new MessageChannel();
      channel.port1.onmessage = () => {
        channel.port1.close();
        resolve();
      };
      channel.port2.postMessage(null);
    });
  }
  return new Promise((resolve) => setTimeout(resolve, 0));
}

/**
 * {@link buildDocument}, yielding to the event loop between placement
 * passes. A build is several passes (band caps, column balancing, contents
 * rounds), each a synchronous re-placement of the document; in a worker
 * this lets a `cancel` posted mid-build be observed at the next pass
 * boundary — `shouldCancel` is polled there as well as inside a pass —
 * instead of after the whole build.
 */
export async function buildDocumentAsync(
  content: PostextContent,
  config?: PostextConfig,
  cache?: MeasurementCache,
  options?: BuildDocumentOptions & { yieldBetweenPasses?: () => Promise<void> },
): Promise<VDTDocument> {
  // Thai, Lao, Khmer and Myanmar text breaks by word lists (#2015).
  if (contentNeedsWordLists(content)) await loadContentWordLists(content);
  const gen = buildDocumentGen(content, config, cache, options);
  const pause = options?.yieldBetweenPasses ?? yieldToEventLoop;
  for (;;) {
    const step = gen.next();
    if (step.done) return step.value;
    await pause();
    if (options?.shouldCancel?.()) throw new BuildCancelledError();
  }
}

/** The build as a generator: one `yield` after every placement pass. With
 *  tapes (`options.tapes`, #1639), a build that does not reach its end
 *  leaves them as the build before left them. */
export function* buildDocumentGen(
  content: PostextContent,
  config?: PostextConfig,
  cache?: MeasurementCache,
  options?: BuildDocumentOptions,
): Generator<void, VDTDocument, void> {
  if (!options?.tapes) return yield* buildDocumentSteps(content, config, cache, options);
  if (tapesRest(options.tapes)) {
    // A short document is laid out without its tapes (#1650).
    const { tapes, ...plain } = options;
    beginLayoutTapes(tapes);
    const doc = yield* buildDocumentSteps(content, config, cache, plain);
    noteTapedPages(tapes, doc.pages.length);
    return doc;
  }
  beginLayoutTapes(options.tapes);
  let ended = false;
  try {
    let doc: VDTDocument;
    try {
      doc = yield* buildDocumentSteps(content, config, cache, options);
    } catch (error) {
      // A step after the placing wrote to a page kept from the build
      // before (it is frozen): the build is done again from nothing.
      if (!(error instanceof TypeError)) throw error;
      let failed: TypeError = error;
      let again: VDTDocument | undefined;
      if (error instanceof PageWithoutMarks) {
        // A page that never had its marks came from a pass of the build
        // before that was not its last: done again from that build, the
        // passes that pair with such a pass placed without it (#1637).
        retryLayoutTapes(options.tapes, error);
        try {
          again = yield* buildDocumentSteps(content, config, cache, options);
        } catch (retried) {
          if (!(retried instanceof TypeError)) throw retried;
          failed = retried;
        }
      }
      if (!again) {
        forgetLayoutTapes(options.tapes, failed);
        again = yield* buildDocumentSteps(content, config, cache, options);
      }
      doc = again;
    }
    ended = true;
    noteTapedPages(options.tapes, doc.pages.length);
    return doc;
  } finally {
    if (!ended) abandonLayoutTapes(options.tapes);
  }
}

function* buildDocumentSteps(
  content: PostextContent,
  config?: PostextConfig,
  cache?: MeasurementCache,
  options?: BuildDocumentOptions,
): Generator<void, VDTDocument, void> {
  const lap = perfLap();
  // The tables and pictures of GitHub-flavoured Markdown join the
  // resources (#1950): every stage below meets them as any other.
  content = gfmContent(content, config);
  // Faces that arrived since the last build drop what was measured in
  // their families, and a config changed in place resolves again (#629).
  const fontSet = options?.fontSet === undefined ? defaultFontSet() : options.fontSet;
  if (fontSet) syncFontSet(fontSet);
  // A chapter in a style of the book's (`chapterStyle:` in its front
  // matter, or the `style` of the part it opens or belongs to) is laid
  // out with that style over the book's settings.
  // A whole book in one document sets each chapter in its own style
  // (`content.chapters`): chapters of one style together, from a new page.
  // An article counts its figures and tables through the document (#2007).
  if (config) config = numberingConfigOf(config, content.markdown, content.metadata, content.continuation);
  const runs = config?.chapterStyles?.length && content.chapters?.length ? chapterRuns(content.markdown, content.chapters, config, content.continuation) : undefined;
  const book = config;
  if (config) config = runs ? chapterConfig(config, runs[0]?.style) : chapterConfigOf(config, content.markdown, content.continuation?.part?.style);
  validateConfigCache(config);
  const read = config;
  lap('build.before');
  let doc = runs && runs.length > 1 ? yield* buildChapterRuns(content, book!, runs, (part, own) => buildDocumentRounds(part, own, cache, options)) : yield* buildDocumentRounds(content, config, cache, options);
  // The warnings below read the book's settings and where each chapter lies.
  lap('build.rounds');
  if (runs && runs.length > 1) config = book;
  // A page kept from the build before that never had its marks stops the
  // build here, before the moves below change the pages of that build.
  beforeMarks(doc.pages);
  // The pages taken from the build before have their places in the source
  // moved before anything reads them: the warnings below name the places
  // of lines (#1637).
  settleMoves(doc.pages);
  // Glossary definitions in the margin (#1989): beside the finished
  // lines; those with no room set as footnotes by one more layout (a
  // single document only: a book of chapter runs leaves them out).
  if (glossaryMarginOf(doc.config)) {
    const single = !(runs && runs.length > 1);
    doc = yield* withGlossaryMargin(doc, content, single ? (next) => buildDocumentRounds(next, config, cache, options) : undefined);
  }
  // The editing layout (#1788): the document says it was on.
  if (content.editing) doc.editing = true;
  // Boxes printed upside down (#1229): their blocks learn the point they
  // turn about.
  markTurnedBoxes(doc);
  // References and markup the source names wrongly: read from the source
  // once, located on the pages of the finished layout. Kept apart from
  // `doc.warnings`, whose entries keep their postext 1.4 shape.
  const warned = options?.warnings !== false;
  const located: ContentWarning[] = [];
  const loose: ContentWarning[] = [];
  if (warned) {
    const bookAnchors = content.outline ? new Set(anchorOutline(content.outline).map((e) => e.anchorId!)) : undefined;
    const bookCitationKeys = content.citations ? new Set(content.citations.items.map((i) => i.id)) : undefined;
    const found = [...collectContentWarnings(content.markdown, config, content.resources ?? [], bookAnchors, bookCitationKeys, content.chapters, content.editing, content.continuation?.glossary),...(indexWarnings.get(doc) ?? [])];
    if (found.length > 0) located.push(...locateContentWarnings(doc, found));
    // Justified CJK lines the composer could not fill within its tracking
    // cap; words of a joining script that run past their line, and styles
    // whose letter-spacing such words do not take.
    // Line numbers set over a float of the side column (#621).
    loose.push(...cjkLooseLineWarnings(doc), ...raggedLineWarnings(doc), ...stackWarnings(doc), ...spaceBreakWarnings(doc), ...hyphenRuleWarnings(doc), ...wordOverflowWarnings(doc), ...(joiningSpacingWarnings.get(doc) ?? []), ...(dropCapWarningsByDoc.get(doc) ?? []), ...lineNumberWarnings(doc), ...codeOverflowWarnings(doc), ...exerciseOverflowWarnings(doc), ...(floatShrinkWarningsByDoc.get(doc) ?? []), ...(textWrapWarningsByDoc.get(doc) ?? []), ...(compositionWarningsByDoc.get(doc) ?? []), ...(composedWarningsByDoc.get(doc) ?? []));
    // Side boxes and side floats set on pages after the text, and what the
    // layout could place nowhere (#639).
    loose.push(...afterTextWarnings(doc), ...(unplacedByDoc.get(doc) ?? []), ...(glossaryMarginWarnings.get(doc) ?? []));
    // Design texts cut to fit their width (#628) and clamped nine-slice images (#2310).
    loose.push(...designTruncationWarnings(doc), ...imageSliceWarnings(doc));
    // Languages hyphenated with another's patterns (#1965).
    loose.push(...hyphenationFallbackWarnings(runs && runs.length > 1 ? runs.map((r) => chapterConfig(book!, r.style)) : [config]));
    // Figure labels at anchors their picture lacks, anchors left without a
    // word in this locale (#860).
    loose.push(...figureLabelWarnings(doc, (b) => (b.sourceStart !== undefined && b.sourceEnd !== undefined ? { start: b.sourceStart, end: b.sourceEnd } : undefined)));
    // Connectors' ends at an anchor their frame's picture lacks (#1057).
    loose.push(...connectorAnchorUnknownWarnings(doc));
    // Composed pages that draw no folio or running head their siblings of
    // the same template and side draw (#1163).
    loose.push(...pageFurnitureWarnings(doc));
    // Decoration texts the frames' content meets or hides (#2276).
    loose.push(...decorationOverlapWarnings(doc));
    // Comic panels whose cell cannot hold their picture's safe area (#556).
    for (const page of doc.pages) {
      if (page.comic) loose.push(...comicPageLayoutWarnings(page.comic));
      // Strips (#566), reported on the page they landed on.
      const strips = new Set<VDTBlock>();
      for (const col of page.columns) for (const b of col.blocks) if (b.comic) strips.add(b);
      for (const b of page.floats ?? []) if (b.comic) strips.add(b);
      for (const b of strips) loose.push(...comicPageLayoutWarnings(b.comic!).map((w) => ({ ...w, pageIndex: page.index })));
    }
  }
  lap('post.warnings');
  // Chinese marks placed where the lines are painted (#193), and the
  // paragraphs whose leading is too tight for their marks or readings.
  const annotations = annotateDocument(doc, doc.config?.cjk);
  // Arabic vowel marks (#376): how far each vocalised line's ink reaches,
  // for the column clip, and the paragraphs whose marks meet a
  // neighbouring line.
  const harakat = annotateArabicMarks(doc);
  // Build `textLineGroups(doc)` once and scan segments once for all five
  // document-wide segment mark passes so absent features pay zero traversal
  // cost (#2342). Ordering is preserved: character styles color text before
  // overline/strike/highlight/markLine read segment colours.
  const markGroups = textLineGroups(doc);
  const wantCharStyle = doc.config?.characterStyles?.some((s) => s.color) ?? false;
  const wantMarkLine = doc.config?.markStyles?.some((s) => s.line) ?? false;
  const linkStyle = doc.config?.links?.style;
  const wantLinkUnderline = !!linkStyle && linkStyle.underline !== 'none' && doc.config.layout.writingMode !== 'vertical-rl';
  let hasCharStyle = false;
  let hasStrike = false;
  let hasHighlight = false;
  let hasMarkLine = false;
  let hasLink = false;
  for (let gi = 0; gi < markGroups.length; gi++) {
    const lines = markGroups[gi]!.lines;
    for (let li = 0; li < lines.length; li++) {
      const line = lines[li]!;
      if (!hasStrike && hasGivenStrike(line)) hasStrike = true;
      if (!hasHighlight && line.highlights !== undefined) hasHighlight = true;
      if (!hasMarkLine && line.marks !== undefined) {
        const lm = line.marks;
        for (let mi = 0; mi < lm.length; mi++) {
          if (lm[mi]!.markLine) { hasMarkLine = true; break; }
        }
      }
      const segs = line.segments;
      if (!segs) continue;
      for (let si = 0; si < segs.length; si++) {
        const seg = segs[si]!;
        if (wantCharStyle && !hasCharStyle && seg.charStyle !== undefined && seg.kind !== 'space') hasCharStyle = true;
        if (!hasStrike && (seg.strike !== undefined || seg.underline !== undefined)) hasStrike = true;
        if (seg.mark !== undefined) {
          hasHighlight = true;
          if (wantMarkLine) hasMarkLine = true;
        }
        if (wantLinkUnderline && !hasLink && seg.href !== undefined) hasLink = true;
      }
    }
  }
  // The colour of the character styles (`:span[…]{style}`), paint only:
  // before the lines below, which take the colour of their text.
  if (hasCharStyle) colorCharacterStyles(doc, markGroups);
  // The rules over `*…*` runs under `bodyText.emphasis: 'overline'`.
  overlineEmphasis(doc);
  // The lines through struck-through text (`~~…~~`).
  if (hasStrike) strikeDocument(doc, markGroups);
  // The bands of the highlight marks (`:mark[…]`, #888).
  if (hasHighlight) highlightDocument(doc, markGroups);
  // Their lines (`markStyles[].line`), in the colour the text took above.
  if (hasMarkLine) markLineDocument(doc, markGroups);
  // The lines under the links (`links.style`, #1402).
  if (hasLink) underlineDocumentLinks(doc, markGroups);
  afterMarks(doc.pages);
  lap('post.marks');
  // Faces the text was set in that the font set could not give (#629).
  const checkFonts = warned && resolveDebugConfig(config?.debug).warnings.missingFont;
  const fallbacks: ContentWarning[] = fontSet && checkFonts
    ? fontFallbacks(documentFontFaces(doc), fontSet).map((f) => ({ kind: 'fontFallback', family: f.family, weight: f.weight, style: f.style, reason: f.reason }))
    : [];
  // Characters a face lacks, which another face drew (#1105). A face
  // missing altogether is a `fontFallback` above, not one per character.
  if (checkFonts) {
    const skip = new Set(fallbacks.flatMap((f) => (f.kind === 'fontFallback' && f.reason === 'missing' ? [faceRequestKey(f)] : [])));
    // What the document's symbol font draws is drawn as it asked (#1460):
    // no family is advised for it, and its places say who draws it.
    const symbolFont = config?.symbolFont?.trim() || undefined;
    const fastScan = scanDocumentGlyphFallbacks(doc, { skip, symbolFont });
    if (fastScan) {
      for (const g of fastScan.fallbacks) fallbacks.push({ kind: 'glyphFallback', ...g });
      if (fastScan.anyMissing) {
        for (const g of glyphFallbackPlaces(doc, { skip, symbolFont, reading: fastScan.reading })) fallbacks.push({ kind: 'glyphFallbackAt', ...g });
      }
    } else {
      // The document is read once for both (#1635), where there is
      // something to check it against.
      const reading = glyphSourcesReady() ? readDocumentTexts(doc) : undefined;
      for (const g of glyphFallbacks(doc, { skip, symbolFont, reading })) fallbacks.push({ kind: 'glyphFallback', ...g });
      // And where: the paragraph each is set in.
      for (const g of glyphFallbackPlaces(doc, { skip, symbolFont, reading })) fallbacks.push({ kind: 'glyphFallbackAt', ...g });
    }
  }
  const pageIdentity = pageIdentityWarnings(doc.pages, doc.pageNumberRestarts);
  if (located.length > 0 || loose.length > 0 || annotations.length > 0 || harakat.length > 0 || fallbacks.length > 0 || pageIdentity.length > 0) {
    doc.contentWarnings = [...located, ...loose, ...annotations, ...harakat, ...fallbacks, ...pageIdentity];
  }
  lap('post.fonts');
  // Config values the build replaced (an unknown number format, a font
  // stack, a side column no column width can take): walked once per build,
  // not per pass — they belong to no page.
  // Kept from the build before while they would read the same (#1792).
  const configWarnings = buildConfigWarnings(config, content.resources, doc.metadata, config === read);
  if (configWarnings.length > 0) doc.configWarnings = configWarnings;
  lap('post.config');
  return doc;
}

/** {@link buildDocumentGen} before the document-wide warnings: the
 *  contents rounds around the balanced build. */
function* buildDocumentRounds(
  content: PostextContent,
  config?: PostextConfig,
  cache?: MeasurementCache,
  options?: BuildDocumentOptions,
): Generator<void, VDTDocument, void> {
  // The floats heading their citing page (#633) carry over from one round
  // of the contents or of the note numbers to the next: the layout barely
  // moves between them, and each round would otherwise settle them again.
  const citing: CitingPageState = { hints: new Map(), refused: new Set() };
  // A document printing its own table of contents (`:::toc` with no
  // host-supplied outline) is laid out with the page labels of the previous
  // build until they no longer change: the contents' own length moves what
  // follows, and a numbering restart after the front matter usually settles
  // it in one extra round.
  if (content.outline === undefined) {
    const parsed = parseMarkdownMemo(extractFrontmatter(content.markdown).content, codeParseOptions(resolveAllConfig(config), content.editing, content.continuation?.glossary));
    // A reference printing an anchor's page (#263) settles the same way.
    const pageRefs = (): boolean => {
      if (!hasAnchorRefs(parsed, new Set((content.resources ?? []).map((r) => r.id)))) return false;
      const resolved = resolveAllConfig(config);
      return printsAnchorPages(parsed, anchorTargetsOf(ownOutline(parsed, resolved, content.continuation)), resolved.crossRefs.defaultStyle);
    };
    if (hasTocDirective(parsed) || hasIndexDirective(parsed) || pageRefs()) {
      let outline = ownOutline(parsed, resolveAllConfig(config), content.continuation, outlineResourcesOf(config, content.resources, content.continuation));
      let doc = withIndexMarks(yield* buildDocumentNumbered({ ...content, outline }, config, cache, options, 0, citing), content);
      for (let round = 0; round < MAX_TOC_ROUNDS; round++) {
        const after = outlineFromDoc(doc, outline);
        if (sameOutline(after, outline)) break;
        outline = after;
        doc = withIndexMarks(yield* buildDocumentNumbered({ ...content, outline }, config, cache, options, round + 1, citing), content);
      }
      return doc;
    }
  }
  return withIndexMarks(yield* buildDocumentNumbered(content, config, cache, options, 0, citing), content);
}

/** A whole book whose chapters are set in more than one style: each run
 *  of chapters of one style laid out in it, after the runs before it, and
 *  the documents joined (`bookChapters.ts`). A book printing its contents
 *  or its index is laid out again while the page labels they print move. */
function* buildChapterRuns(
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
      continuation = nextRunContinuation(doc, continuationAfter({ markdown, ...(content.resources ? { resources: content.resources } : {}) }, config, sent), content);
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
function ownOutline(parsed: readonly ContentBlock[], resolved: ResolvedConfig, continuation: LayoutContinuation | undefined, resources?: OutlineResources): OutlineEntry[] {
  const outline = computeOutline(notesAsPrinted(parsed, resolved.footnotes.placement), resolved, continuation?.headings, continuation?.statementCounters, resources);
  return hasExercises(parsed) ? nameExerciseAnchors(outline, exerciseOutline(parsed, resolved, continuation).records) : outline;
}

/** The number each note's marker prints in `doc` (its first marker). */
function printedFootnoteNumbers(doc: VDTDocument): Map<string, string> {
  const out = new Map<string, string>();
  for (const block of doc.blocks) {
    if (block.footnoteNote !== undefined) continue;
    for (const line of block.lines) {
      for (const seg of line.segments ?? []) {
        if (seg.footnoteId !== undefined && !out.has(seg.footnoteId)) out.set(seg.footnoteId, seg.text);
      }
    }
  }
  return out;
}

/** Builds a document numbering its notes by page (or column) gets at most,
 *  beyond the first, for the numbers to settle. */
const MAX_FOOTNOTE_ROUNDS = 3;

/**
 * {@link buildDocumentBalanced}, with `footnotes.numbering: 'page'`,
 * `'column'` or `'spread'`: a note's number depends on the page the layout
 * sets it on,
 * so the document is numbered by chapter, laid out, numbered again where
 * its notes landed, and laid out with those numbers until they no longer
 * change (as the contents' page labels are). A circled marker is the same
 * width whatever its number, so the second build reflows nothing and the
 * numbers hold; a decimal one may move a line (9 → 10), hence the bound.
 */
function* buildDocumentNumbered(
  content: PostextContent,
  config?: PostextConfig,
  cache?: MeasurementCache,
  options?: BuildDocumentOptions,
  tocRound = 0,
  citing?: CitingPageState,
): Generator<void, VDTDocument, void> {
  let doc = yield* buildDocumentBalanced(content, config, cache, options, tocRound, undefined, citing);
  const f = doc.config.footnotes;
  if ((f.placement !== 'column' && f.placement !== 'spread') || (f.numbering !== 'page' && f.numbering !== 'column' && f.numbering !== 'spread')) return doc;
  for (let round = 0; round < MAX_FOOTNOTE_ROUNDS; round++) {
    const used = printedFootnoteNumbers(doc);
    if (used.size === 0) break;
    // A spread counts its notes in citation order: the order of the first
    // markers, which `used` holds.
    const order = f.numbering === 'spread' ? new Map([...used.keys()].map((id, i) => [id, i])) : undefined;
    const placed = numberFootnotesByPlacement(doc.pages, f.numbering, footnoteFormatOf(f, doc.config.numerals), f.markerTemplate, doc.pageIndexOffset ?? 0, order).numbers;
    // A note the layout set nowhere keeps the number it had.
    const next = new Map(used);
    for (const [id, number] of placed) next.set(id, number);
    if (sameFootnoteNumbers(next, used)) break;
    doc = yield* buildDocumentBalanced(content, config, cache, options, tocRound, next, citing);
  }
  return doc;
}

export const now = (): number => (typeof performance !== 'undefined' ? performance.now() : Date.now());
