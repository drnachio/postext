// Lay a book out the way the Sandbox does: chapter by chapter, each one
// continuing the last (`buildBundle`), with the maths and citation engines
// loaded only when the text needs them. Problems the engine reports are
// collected with the chapter file and line they come from.

import {
  createMeasurementCache,
  extractFrontmatter,
  formatWarning,
  glyphFallbacks,
  initMathEngine,
  initMusicEngine,
  contentNeedsWordLists,
  loadContentWordLists,
  markdownHasScore,
  type ContentWarning,
  type MeasurementCache,
  type ParseIssue,
  type VDTDocument,
} from 'postext';
import { buildBundle, chapterParseOptions, holdParseMemo, parseMarkdownWithIssuesMemo, prewarmChaptersParseMemo, type BundleLayoutCache } from 'postext/bundle';
import { layOutOnWorkers, pageHintsOf, poolSize, type LayoutSource } from './layoutPool';
import { UsageError, type Options } from './args';
import type { FontSet } from './fonts';
import { blockPlaces, fontFaceDiagnostics, fontFaceKey, glyphFirstPlaces, type FontFallbackRecord, type PlaceOf } from './fonts/diagnostics';
import type { Book, BookChapter } from './input';
import { parseChapterList } from './input';
import type { Reporter } from './log';

export interface Layout {
  /** One document per chapter laid out. */
  docs: VDTDocument[];
  /** The chapters laid out (all, or those of --chapters). */
  chapters: BookChapter[];
  pageCount: number;
  /** For each chapter, whether this layout laid it out (false: the
   *  document of an earlier layout stands, from the layout cache). */
  laidOut: boolean[];
}

const MATH_RE = /\$[^$\n]+\$|\$\$/;
/** `[@key]`, `@key` after a space or bracket, or a front-matter bibliography. */
const CITATION_RE = /\[[^\]\n]*@[\p{L}\d_][^\]\n]*\]|^(?:references|bibliography|csl|citation-style)\s*:/mu;

let citeprocLoaded = false;

type ParseIssues = ParseIssue[];
/** The parse problems of each chapter text of the last layout: --watch
 *  parses again only the chapters that changed. */
let issuesByText = new Map<string, ParseIssues>();

/** "chapters/02.md:14" for an offset in a chapter's Markdown. */
export function sourceAt(chapter: BookChapter | undefined, offset: number | undefined): string | undefined {
  if (!chapter || offset === undefined || offset < 0) return undefined;
  const line = chapter.markdown.slice(0, offset).split('\n').length;
  return `${chapter.file ?? chapter.title}:${line}`;
}

export function selectChapters(book: Book, opts: Options): BookChapter[] {
  const spec = opts.string('chapters');
  if (!spec) return book.chapters;
  return parseChapterList(spec, book.chapters.length).map((i) => book.chapters[i]!);
}

/**
 * `config` as the command line lays it out: as it is. The text is shaped
 * in the language the book asks for, as in a browser (#1945), whether it
 * is measured from the font files with HarfBuzz (#1942, the default) or
 * with Skia (`POSTEXT_MEASURE=skia`): since @napi-rs/canvas 1.1 Skia's
 * canvas shapes by `ctx.lang` (#2135). Up to 1.0 it took a language and
 * shaped without it, and the command line laid its books out with
 * `bodyText.shapingLanguage: 'host'` when measuring with it (#764).
 */
export function shapedAsMeasured<T extends { bodyText?: object }>(config: T): T {
  return config;
}

/** Load the engines the text needs (maths, music, citations): each thread
 *  that lays chapters out loads its own. */
export async function prepareEngines(text: readonly string[], book: Book, reporter: Reporter): Promise<void> {
  if (text.some((t) => MATH_RE.test(t))) await reporter.time('math', () => initMathEngine());
  if (text.some((t) => markdownHasScore(t)) || book.resources.some((r) => r.kind === 'score')) await reporter.time('music', () => initMusicEngine());
  // The word lists of Thai, Lao, Khmer and Myanmar text (#2015).
  const content = { markdown: text.join('\n'), resources: book.resources };
  if (contentNeedsWordLists(content)) await reporter.time('word lists', () => loadContentWordLists(content));
  if (!citeprocLoaded && text.some((t) => CITATION_RE.test(t))) {
    await reporter.time('citations', () => import('postext-citeproc/register'));
    citeprocLoaded = true;
  }
}

/** Lay `book` out. With a `layoutCache` (--watch), only the chapters whose
 *  inputs changed since the layout that filled it are laid out again.
 *  With a `source` (how the book was opened), a long book is laid out on
 *  several threads (#1611, `--threads`): the same documents, sooner. */
export async function layOut(
  book: Book,
  opts: Options,
  reporter: Reporter,
  cache?: MeasurementCache,
  fonts?: FontSet,
  layoutCache?: BundleLayoutCache,
  source?: LayoutSource,
): Promise<Layout> {
  const chapters = selectChapters(book, opts);
  const text = chapters.map((c) => c.markdown);
  await prepareEngines(text, book, reporter);
  const config = shapedAsMeasured(book.config);
  const releaseMemo = holdParseMemo();
  let docs: VDTDocument[];
  try {
    const uncachedBodies: string[] = [];
    const bodyToRaw = new Map<string, string>();
    for (const [i, chapter] of chapters.entries()) {
      if (issuesByText.has(chapter.markdown)) continue;
      const body = i === 0 ? extractFrontmatter(chapter.markdown).content : chapter.markdown;
      uncachedBodies.push(body);
      bodyToRaw.set(body, chapter.markdown);
    }
    if (uncachedBodies.length >= 2) {
      prewarmChaptersParseMemo(uncachedBodies, (body) => chapterParseOptions(bodyToRaw.get(body) ?? body, config));
    }
    const issues = new Map<string, ParseIssues>();
    for (const [i, chapter] of chapters.entries()) {
      let found = issues.get(chapter.markdown) ?? issuesByText.get(chapter.markdown);
      if (found === undefined) {
        const fm = i === 0 ? extractFrontmatter(chapter.markdown) : undefined;
        const body = fm ? fm.content : chapter.markdown;
        const offset = fm ? fm.contentOffset : 0;
        const raw = parseMarkdownWithIssuesMemo(body, chapterParseOptions(chapter.markdown, config)).issues;
        found = offset === 0 ? raw : raw.map((issue) => ({ ...issue, sourceStart: issue.sourceStart + offset, sourceEnd: issue.sourceEnd + offset }));
      }
      issues.set(chapter.markdown, found);
      for (const issue of found) {
        reporter.warn({ kind: issue.kind, severity: 'warning', message: describeIssue(issue), at: sourceAt(chapters[i], issue.sourceStart) });
      }
    }
    issuesByText = issues;
    // Where the book starts (`preset.json`'s `start`) is where its first
    // chapter does: a selection that leaves that chapter out (--chapters) is
    // laid out from page 1, as it always was.
    const start = chapters[0] === book.chapters[0] ? book.start : undefined;
    // A loose file has no edition unless its caller selects one. The
    // synthetic book's default 'en' must not override its own settings.
    const locale = book.kind === 'markdown' ? opts.string('locale') : book.locale;
    const bundle = { chapters, config, ...(locale ? { locale } : {}), resources: book.resources, ...(start ? { start } : {}) };
    const onThisThread = (): VDTDocument[] => buildBundle(bundle, {
      cache: cache ?? createMeasurementCache(),
      ...(layoutCache ? { layoutCache } : {}),
    });
    const hints = source ? pageHintsOf(book, chapters, source) : undefined;
    const workers = poolSize(opts, chapters, source, layoutCache !== undefined, hints !== undefined);
    docs = await reporter.time('layout', async () => {
      if (workers === 0) return onThisThread();
      try {
        const laid = await layOutOnWorkers(bundle, source!, opts, workers, undefined, hints);
        reporter.detail(`  laid out on ${workers} threads: ${laid.layouts} chapter layouts in ${laid.rounds} rounds${hints ? ', from the pages of the book\'s layouts file' : ''}`);
        return laid.docs;
      } catch (err) {
        if (err instanceof UsageError) throw err;
        // The pool is a short cut: whatever stops it, the book is laid out here.
        reporter.detail(`  ${err instanceof Error ? err.message : String(err)}; laying out on one thread`);
        return onThisThread();
      }
    });
  } finally {
    releaseMemo();
  }
  const laidOut = layoutCache ? layoutCache.stats.laidOut : docs.map(() => true);
  docs.forEach((doc, i) => reporter.detail(`  ${laidOut[i] ? 'laid out' : 'kept'} ${chapters[i]!.file ?? chapters[i]!.title}: ${doc.pages.length} pages`));
  docs.forEach((doc, i) => reportDocWarnings(doc, chapters[i]!, reporter, !!fonts));
  // What the faces of the pages fell back to (#2415): a family found
  // nowhere, a face the family ships that was not loaded (#741), a weight
  // it does not ship, the book's own fallback; with where each is first set.
  const placeOf: PlaceOf = (i, place) => {
    const at = sourceAt(chapters[i], place.sourceStart);
    const page = pageLabelOf(docs[i]!, place.pageIndex);
    return { ...(at ? { at } : {}), ...(page ? { page } : {}) };
  };
  const fallbacks: FontFallbackRecord[] = [];
  if (fonts) {
    const found = fontFaceDiagnostics(docs, fonts, placeOf);
    fallbacks.push(...found.records);
    for (const warning of found.warnings) reporter.warn(warning);
  }
  // Characters a face lacks (#1105): each chapter's build found its own,
  // reported once per face for the book, where they are first set.
  if (docs.some((doc) => doc.contentWarnings?.some((w) => w.kind === 'glyphFallback'))) {
    const first = glyphFirstPlaces(docs, placeOf);
    // What the book's symbol font draws needs no advice (#1460).
    for (const g of glyphFallbacks(docs, { symbolFont: book.config.symbolFont?.trim() || undefined })) {
      const where = first.get(fontFaceKey(g)) ?? {};
      const requested = { family: g.family, weight: g.weight, style: g.style };
      fallbacks.push({ kind: 'glyph', expected: false, requested, ...(g.supplier ? { resolved: { family: g.supplier } } : {}), characters: g.characters, count: g.count, ...where });
      reporter.warn({
        kind: 'glyphFallback',
        severity: 'warning',
        message: formatWarning({ kind: 'glyphFallback', ...g }),
        ...where,
        data: { family: g.family, weight: g.weight, style: g.style, characters: g.characters, count: g.count, ...(g.supplier ? { supplier: g.supplier } : {}), requested, ...(g.supplier ? { resolved: { family: g.supplier } } : {}) },
      });
    }
  }
  reporter.data.fonts = { fallbacks, unexpected: fallbacks.filter((f) => !f.expected).length };
  const pageCount = docs.reduce((n, d) => n + d.pages.length, 0);
  reporter.data.pages = pageCount;
  return { docs, chapters, pageCount, laidOut };
}

function describeIssue(issue: { kind: string; containerName?: string; directiveName?: string }): string {
  switch (issue.kind) {
    case 'strayFence':
      // #1125: one-line directives take no closing fence.
      return `a bare ::: after :::${issue.directiveName ?? 'directive'} closes nothing (the directive is one line): the fence is dropped, delete it`;
    case 'unclosedMath':
      return 'a $ opens maths that never closes';
    case 'unclosedContainer':
      // A composed page closes with a bare fence of as many colons (#854).
      if (issue.containerName === 'composedPage') return 'a ::::page is never closed by a fence of as many colons';
      return 'a ::: block is never closed';
    default:
      return issue.kind;
  }
}

/** The page a book-absolute page index prints as. */
export function pageLabelOf(doc: VDTDocument, pageIndex: number | undefined): string | undefined {
  if (pageIndex === undefined) return undefined;
  const local = pageIndex - (doc.pageIndexOffset ?? 0);
  const page = doc.pages[local] ?? doc.pages[pageIndex];
  return page ? String(page.pageLabel ?? page.pageNumberValue ?? local + 1) : undefined;
}

/** A `frameOverflow`'s data for `--json` (#858): where, the steps of the
 *  reflow ladder it tried, and the proposals with their values. */
function frameOverflowData(w: Extract<ContentWarning, { kind: 'frameOverflow' }>): Record<string, unknown> {
  return {
    template: w.template,
    frame: w.frame,
    fenceIndex: w.fenceIndex,
    ...(w.locale ? { locale: w.locale } : {}),
    overflowMm: w.overflowMm,
    configPath: w.configPath,
    stepsTried: w.stepsTried,
    scale: w.scale,
    ...(w.imageScale !== undefined ? { imageScale: w.imageScale } : {}),
    proposals: w.proposals,
  };
}

/** A `frameCovered` / `frameOutsideArea`'s data for `--json` (#1053), and
 *  a `decorationOverlap`'s (#2276). */
function overlapData(w: Extract<ContentWarning, { kind: 'frameCovered' | 'frameOutsideArea' | 'decorationOverlap' }>): Record<string, unknown> {
  const { kind: _kind, sourceStart: _start, sourceEnd: _end, pageIndex: _page, ...data } = w;
  return data;
}

/** A `diagram` warning's data for `--json` (#2033): its problem and fields,
 *  the schema `postext diagram` gives the same diagram. */
export function diagramWarningData(w: Extract<ContentWarning, { kind: 'diagram' }>): Record<string, unknown> {
  const { kind: _k, sourceStart: _s, sourceEnd: _e, pageIndex: _p, ...rest } = w as typeof w & { sourceStart?: number; sourceEnd?: number; pageIndex?: number };
  return rest;
}

function reportDocWarnings(doc: VDTDocument, chapter: BookChapter, reporter: Reporter, checkFaces: boolean): void {
  type Any = Parameters<typeof formatWarning>[0] & { sourceStart?: number; pageIndex?: number };
  // The page tree describes synthesized faces for a browser. With a font
  // catalogue, fontFaceDiagnostics distinguishes an unloaded cut from one
  // the family never shipped, once per book and with its first location.
  const content = (doc.contentWarnings ?? []).filter(w =>
    w.kind !== 'glyphFallback' && !(checkFaces && w.kind === 'fontFallback' && w.reason === 'synthesized'));
  const all: Any[] = [...(doc.warnings ?? []), ...content, ...(doc.configWarnings ?? [])] as Any[];
  let blocks: ReturnType<typeof blockPlaces> | undefined;
  for (const w of all) {
    const local = w.pageIndex !== undefined ? doc.pages[w.pageIndex] : undefined;
    // A paragraph whose characters another face draws (#2415): where it is.
    if (w.kind === 'glyphFallbackAt') {
      const place = (blocks ??= blockPlaces(doc)).get(w.blockId);
      const at = sourceAt(chapter, place?.sourceStart);
      const page = pageLabelOf(doc, place?.pageIndex);
      reporter.warn({
        kind: w.kind,
        severity: 'warning',
        message: formatWarning(w),
        ...(at ? { at } : {}),
        ...(page ? { page } : {}),
        data: { requested: { family: w.family, weight: w.weight, style: w.style }, characters: w.characters, ...(w.supplier ? { resolved: { family: w.supplier } } : {}) },
      });
      continue;
    }
    reporter.warn({
      kind: w.kind,
      // A template frame left empty is a note (#854): a page may leave a
      // frame unused on purpose; so is an anchor this edition leaves
      // without a word (#860), a word too long for its line divided at a
      // syllable (#1150), and a caption that prints its label alone (#1151):
      // a numbered plate may want no more.
      // So is a construct of GitHub-flavoured Markdown the build converted
      // (#1950): what was written is what prints. And a listing whose long
      // lines turned over (`codeStyle.overflow: 'wrap'`, the default,
      // #2432): every character prints, marked; one shrunk or clipped
      // stays a warning.
      severity: w.kind === 'slotEmpty' || w.kind === 'anchorUnlabelled' || w.kind === 'wordDividedBySyllable' || w.kind === 'emptyCaption' || w.kind === 'gfmConverted' || (w.kind === 'codeOverflow' && w.mode === 'wrap') ? 'info' : 'warning',
      ...(w.kind === 'gfmConverted' ? { data: { construct: w.construct, ...(w.resourceId ? { resourceId: w.resourceId } : {}) } } : {}),
      // A resource set in the text that moved on (#1151): which, and the
      // room it left.
      ...(w.kind === 'resourceMoved' ? { data: { resourceId: w.resourceId, emptyMm: w.emptyMm } } : {}),
      // A composed page that draws no folio or running head its siblings
      // draw (#1163): the template, the element and how many draw it.
      ...(w.kind === 'folioMissing' ? { data: { template: w.template, elementId: w.elementId, slot: w.slot, folio: w.folio, side: w.side, drawnOn: w.drawnOn, siblings: w.siblings } } : {}),
      message: formatWarning(w),
      at: sourceAt(chapter, w.sourceStart),
      ...(local ? { page: String(local.pageLabel ?? local.pageNumberValue) } : {}),
      ...(w.kind === 'frameOverflow' ? { data: frameOverflowData(w) } : {}),
      // How far a frame's content went on (#859).
      ...(w.kind === 'continueTargetMissing' ? { data: { template: w.template, frame: w.frame, fenceIndex: w.fenceIndex, target: w.target, ...(w.before ? { before: true } : {}), ...(w.fromChapter !== undefined ? { fromChapter: w.fromChapter } : {}), configPath: w.configPath } } : {}),
      ...(w.kind === 'frameContinuationLimit' ? { data: { template: w.template, frame: w.frame, fenceIndex: w.fenceIndex, pages: w.pages, overflowMm: w.overflowMm, configPath: w.configPath } } : {}),
      // A frame under another, or past what holds it (#1053): where, which
      // frames, how much, and the fixes with their values.
      // A decoration text a frame's content meets (#2276): the frame, the
      // element (its pointer), the words of each and the area.
      ...(w.kind === 'frameCovered' || w.kind === 'frameOutsideArea' || w.kind === 'decorationOverlap' ? { data: overlapData(w) } : {}),
      ...(w.kind === 'duplicatePageId' ? { data: { id: w.id, firstPageIndex: w.firstPageIndex } } : {}),
      ...(w.kind === 'duplicatePageLabel' ? { data: { label: w.label, firstPageIndex: w.firstPageIndex } } : {}),
      ...(w.kind === 'pageLabelOutOfSequence' ? { data: { label: w.label, previousLabel: w.previousLabel, expectedLabel: w.expectedLabel } } : {}),
      // A figure's label and its anchor (#860): where, in which locale.
      ...(w.kind === 'labelAnchorUnknown' || w.kind === 'anchorUnlabelled'
        ? { data: { resourceId: w.resourceId, anchor: w.anchor, ...(w.kind === 'labelAnchorUnknown' ? { known: w.known, ...(w.connector !== undefined ? { connector: w.connector, frame: w.frame } : {}) } : { style: w.style }), ...(w.locale ? { locale: w.locale } : {}) } }
        : {}),
      // Words on a picture that do not fit or that meet (#902).
      ...(w.kind === 'labelOverflow'
        ? { data: { resourceId: w.resourceId, text: w.text, ...(w.anchor !== undefined ? { anchor: w.anchor } : {}), widthPct: w.widthPct, scale: w.scale, ...(w.locale ? { locale: w.locale } : {}) } }
        : {}),
      // A diagram's problem (#2033): the fields `postext diagram` reports.
      ...(w.kind === 'diagram' ? { data: diagramWarningData(w) } : {}),
      ...(w.kind === 'labelOverlap'
        ? { data: { resourceId: w.resourceId, text: w.text, ...(w.anchor !== undefined ? { anchor: w.anchor } : {}), with: w.with, ...(w.withAnchor !== undefined ? { withAnchor: w.withAnchor } : {}), ...(w.withSymbol !== undefined ? { withSymbol: w.withSymbol } : {}), count: w.count, ...(w.locale ? { locale: w.locale } : {}) } }
        : {}),
    });
  }
}
