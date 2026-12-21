// What a pass does once every block is placed: unplaced resources, document
// rules, labels and the warnings the result carries (#1278).
import { type ContentWarning, type VDTColumn, pageIsVertical, pageIsMirrored } from '../../../../vdt.js';
import { unplacedByDoc, joiningSpacingWarnings, dropCapWarningsByDoc, floatShrinkWarningsByDoc, textWrapWarningsByDoc, composedWarningsByDoc, compositionWarningsByDoc } from '../../warnings.js';
import { centrePageText } from '../../passHelpers.js';
import { hereResourcesNotEmbedded } from '../../../floats/hereNotEmbedded.js';
import { paragraphResourcesCitedInNotes } from '../../../floats/paragraphEmbeds.js';
import { effectiveResourceTypes } from '../../../../defaults/resources/resourceTypes.js';
import { dimensionToPx } from '../../../../units.js';
import { pageLayoutOf } from '../../../blocks/placement.js';
import { paperByBlock, stampPagePaper } from '../../../pages/paper.js';
import { stampDieCuts } from '../../../pages/dieCuts.js';
import { buildPageLabels } from '../../../../numerals/numbering.js';
import { stampComposedPageIdentity } from '../../../../composed/identity/pageIdentity.js';
import { fillPageMarks, stampCarriedSource, carriedByDoc } from '../../pageMarks.js';
import { buildLineNumbers } from '../../../text/lineNumbers.js';
import { buildHeadersAndFooters } from '../../../pages/headerFooter.js';
import { flowColorValues } from '../../../sections/partPalette.js';
import { paletteTints, tintPaperOf } from '../../../../defaults/shared.js';
import { addPrintColors, resourceTintColors } from '../../../sections/partPalette/printColors.js';
import { leadingBoldText } from '../../../pages/placeholders.js';
import { buildCodeLineNumbers } from '../../../code/codeLines.js';
import { stampCentralBaselines } from '../../../text/verticalMetrics.js';
import { orientLinesToFrames } from '../../../blocks/mirrorFrame.js';
import { stampFigureLabelRects } from '../../../../composed/labels.js';
import { joiningLetterSpacingWarnings, dropCapWarnings, floatShrinkWarnings, pictureBelowPrintSizeWarnings, emptyCaptionWarnings, snippetEdgeWarnings, snippetNumberWarnings } from '../../../contentWarnings.js';
import { floatPinWarnings } from '../../../contentWarnings/floatPinWarnings.js';
import { diagramWarnings } from '../../../contentWarnings/diagramWarnings.js';
import { mathWarnings } from '../../../contentWarnings/mathWarnings.js';
import type { PostextConfig, Resource, ResolvedCalloutStyleConfig } from '../../../../types.js';
import type { VDTDocument } from '../../../../vdt/document.js';
import type { LayoutContinuation } from '../../../../types/content.js';
import { presentTag } from '../../../../hyphenation/locale.js';
import { type ContentBlock, spaceDirectiveLines, CHIP_PLACEHOLDER } from '../../../../parse/index.js';
import { MATH_PLACEHOLDER } from '../../../../parse/inlineMath.js';
import type { ImportedJumps } from '../../../../composed/carry.js';
import type { ParagraphContainerPlan } from '../../../callouts/paragraphContainers.js';
import type { PlannedCallout } from '../../../callouts/calloutLayout.js';
import type { PlannedFloat } from '../../../floats/floatPlacement.js';
import type { CitingPageSlot, CitingPageRefusal } from '../../passTypes.js';
import type { DropCapNote } from '../../../blocks/measureContentBlock.js';
import type { PageNumberSegment } from '../../../../numerals/numbering/pageLabels.js';
import type { VDTBlock } from '../../../../vdt/blocks.js';
import type { VDTComposedPage } from '../../../../vdt/pages/composed.js';
import type { StoryJump } from '../../../../composed/carryTypes.js';
import type { PassSetupState } from '../setupState.js';
import { standsAsMade } from '../../passMade.js';
import { type HeadingLevelResolver, flowHeadingStyleId, headingIsHidden } from '../../../sections/headingStyles.js';
import { perfNow, perfTap } from '../../../../util/perfTap.js';

/** Band-0 `span: 'page'` opener headings temporarily marked `hidden` during
 *  deferred passes so balancing (`columnGaps` / `bandCaps`) sees the same
 *  visible column heads before `buildHeadersAndFooters` runs. */
const preHiddenOpeners = new WeakSet<VDTBlock>();

function preHidePageOpeners(doc: VDTDocument, levels: HeadingLevelResolver): void {
  for (const page of doc.pages) {
    let found = false;
    for (const col of page.columns) {
      if ((col.band ?? 0) > 0) continue;
      for (const block of col.blocks) {
        if (block.type !== 'heading' || !block.headingLevel) continue;
        const lvl = levels.forLevel(block.headingLevel, flowHeadingStyleId(block));
        if (!lvl || lvl.span !== 'page' || headingIsHidden(block, lvl)) continue;
        if (!block.hidden) {
          block.hidden = true;
          preHiddenOpeners.add(block);
        }
        found = true;
        break;
      }
      if (found) break;
    }
  }
}

function clearPreHiddenOpeners(doc: VDTDocument): void {
  for (const page of doc.pages) {
    for (const col of page.columns) {
      if ((col.band ?? 0) > 0) continue;
      for (const block of col.blocks) {
        if (preHiddenOpeners.has(block)) {
          delete block.hidden;
          preHiddenOpeners.delete(block);
        }
      }
    }
  }
}

/** What createPassFinish takes from the pass. */
export interface PassFinishDeps {
  editionLocale: string | undefined;
  config: PostextConfig | undefined;
  givenResources: Resource[] | undefined;
  dpi: number;
  doc: VDTDocument;
  continuation: LayoutContinuation | undefined;
  bodyOffset: number;
  chapterEndNotes: boolean;
  codeBoxes: { blocks: ContentBlock[]; wrapped: boolean; };
  contentBlocks: ContentBlock[];
  /** The footnotes' definitions, by id. */
  footnoteDefs: Map<string, ContentBlock>;
  carried: ImportedJumps | undefined;
  resourceById: Map<string, Resource>;
  paragraphContainers: ParagraphContainerPlan;
  calloutFloats: Map<number, { plan: PlannedCallout; style: ResolvedCalloutStyleConfig; }>;
  pendingFloats: PlannedFloat[];
  /** The resources the float plan kept a pin for (`placement.pin`). */
  pinnedFloats: ReadonlySet<string>;
  pendingSideBoxes: { startIdx: number; plan: PlannedCallout; style: ResolvedCalloutStyleConfig; pageIndex: number; }[];
  openerFloatNotes: ContentWarning[];
  awaitingSideBoxes: { box: { startIdx: number; plan: PlannedCallout; style: ResolvedCalloutStyleConfig; }; pageIndex: number; band: number; column: VDTColumn; refY: number; }[];
  centredPages: Set<number>;
  reservedOf: (col: VDTColumn) => { top: number; bottom: number; };
  textWrapNotes: ContentWarning[];
  movedNotes: ContentWarning[];
  settleCitingPageFloats: () => { proposals: Map<string, CitingPageSlot>; refused: Map<string, CitingPageRefusal>; };
  joiningLetterSpacing: Set<number>;
  dropCapNotes: Map<number, DropCapNote>;
  reserveLeftoverNotes: () => void;
  dropChapterEndNotes: () => void;
  ruleChapterEndNotes: () => void;
  setColumnNotes: () => void;
  spanPlacedInBand: Set<number>;
  cappedBandColumns: Map<number, readonly VDTColumn[]>;
  pageNumberSegments: PageNumberSegment[];
  isFreeHeading: (b: VDTBlock) => boolean;
  columnsNotes: ContentWarning[];
  capClipsLines: (cols: readonly VDTColumn[]) => boolean;
  shortListWarnings: () => ContentWarning[];
  headingClaimWarnings: () => ContentWarning[];
  tocGroupWarnings: () => ContentWarning[];
  composedNotes: ContentWarning[];
  fenceEnd: Map<VDTComposedPage, number>;
  pendingJumps: StoryJump[];
  placeStripTexts: () => void;
  setup: PassSetupState;
  headingLevels: HeadingLevelResolver;
  defer?: boolean;
}

/** Whether a chapter's content blocks or footnotes may contain any math
 *  formula (`mathDisplay`, inline math placeholder, or TOC/index entries). */
function hasMathBlocks(contentBlocks: readonly ContentBlock[], footnoteDefs: ReadonlyMap<string, ContentBlock>): boolean {
  for (let i = 0; i < contentBlocks.length; i++) {
    const b = contentBlocks[i]!;
    if (b.type === 'mathDisplay' || b.toc !== undefined || b.index !== undefined || b.text.includes(MATH_PLACEHOLDER)) return true;
  }
  for (const b of footnoteDefs.values()) {
    if (b.type === 'mathDisplay' || b.text.includes(MATH_PLACEHOLDER)) return true;
  }
  return false;
}

/** Whether a chapter's content blocks, footnotes, carried jumps, or composed
 *  pages may contain inline chips whose run order needs mirroring. */
function mayHaveChipBlocks(
  doc: VDTDocument,
  contentBlocks: readonly ContentBlock[],
  footnoteDefs: ReadonlyMap<string, ContentBlock>,
  carried: ImportedJumps | undefined,
): boolean {
  if (carried !== undefined) return true;
  for (let i = 0; i < doc.pages.length; i++) {
    if (doc.pages[i]!.composed !== undefined) return true;
  }
  const check = (b: ContentBlock): boolean => {
    if (b.toc !== undefined || b.index !== undefined || b.type === 'code') return true;
    if (b.type === 'containerStart' && (b.containerName === 'exercise' || b.containerName === 'solution' || b.containerName === 'hint')) return true;
    if (b.type === 'directive' && b.directiveName === 'solutions') return true;
    if (b.inlineCode && b.inlineCode.length > 0) return true;
    if (b.text.includes(CHIP_PLACEHOLDER)) return true;
    if (b.spans) {
      for (let i = 0; i < b.spans.length; i++) if (b.spans[i]!.chip !== undefined) return true;
    }
    return false;
  };
  for (let i = 0; i < contentBlocks.length; i++) if (check(contentBlocks[i]!)) return true;
  for (const b of footnoteDefs.values()) if (check(b)) return true;
  return false;
}

export function createPassFinish(deps: PassFinishDeps) {
  const {
    config, givenResources, dpi, doc, continuation, bodyOffset, chapterEndNotes, codeBoxes,
    contentBlocks, footnoteDefs, carried, resourceById, paragraphContainers, calloutFloats, pendingFloats, pinnedFloats,
    pendingSideBoxes, openerFloatNotes, awaitingSideBoxes, centredPages, reservedOf, textWrapNotes,
    movedNotes, settleCitingPageFloats, joiningLetterSpacing, dropCapNotes, reserveLeftoverNotes,
    dropChapterEndNotes, ruleChapterEndNotes, setColumnNotes, spanPlacedInBand, cappedBandColumns,
    pageNumberSegments, isFreeHeading, columnsNotes, capClipsLines, shortListWarnings,
    headingClaimWarnings, tocGroupWarnings, composedNotes, fenceEnd, pendingJumps, placeStripTexts,
    setup, headingLevels, defer,
  } = deps;
  // Nothing leaves the layout unseen (#639): pass-local queues & notes stay
  // per-pass so `spliceSegments` can merge warning maps across passes.
  const unplaced: ContentWarning[] = [];
  const sourceOf = (from: number, to: number): { sourceStart?: number; sourceEnd?: number } => {
    const first = contentBlocks[from];
    const last = contentBlocks[to];
    return first && last ? { sourceStart: first.sourceStart + bodyOffset, sourceEnd: last.sourceEnd + bodyOffset } : {};
  };
  for (const box of [...awaitingSideBoxes.map((w) => w.box), ...pendingSideBoxes]) {
    unplaced.push({ kind: 'unplaced', ...sourceOf(box.startIdx, box.plan.endIdx) });
  }
  for (const f of pendingFloats) {
    const box = f.callout ? calloutFloats.get(f.callout.startIdx) : undefined;
    unplaced.push(box
      ? { kind: 'unplaced', ...sourceOf(f.callout!.startIdx, box.plan.endIdx) }
      : { kind: 'unplaced', resourceId: f.resourceId, ...sourceOf(f.firstBlockIdx, f.firstBlockIdx) });
  }
  const resources = givenResources ?? [];
  const incorporated = new Set(Object.keys(continuation?.resourceNumbers ?? {}));
  for (const r of hereResourcesNotEmbedded(contentBlocks, resources, effectiveResourceTypes(config, resources), incorporated)) {
    unplaced.push({ kind: 'hereNotEmbedded', resourceId: r.resourceId, sourceStart: r.sourceStart + bodyOffset, sourceEnd: r.sourceEnd + bodyOffset });
  }
  for (const r of paragraphResourcesCitedInNotes(contentBlocks, footnoteDefs.values(), resources, effectiveResourceTypes(config, resources), incorporated)) {
    unplaced.push({ kind: 'paragraphCitedInNote', resourceId: r.resourceId, sourceStart: r.sourceStart + bodyOffset, sourceEnd: r.sourceEnd + bodyOffset });
  }
  if (unplaced.length > 0) unplacedByDoc.set(doc, unplaced);

  // The notes, in the room the flow reserved for them.
  reserveLeftoverNotes();
  setColumnNotes();
  // After the chapter (`chapterEnd`), the notes that close a column drop
  // to its foot: the room left over stays between the text and them.
  if (chapterEndNotes && setup.resolved.footnotes.chapterEndAlign === 'foot') dropChapterEndNotes();
  if (chapterEndNotes) ruleChapterEndNotes();
  for (const index of centredPages) {
    const page = doc.pages[index];
    if (page && !standsAsMade(page)) centrePageText(page, reservedOf);
  }
  // The text panels of the strips, where the strips stand now (#959).
  placeStripTexts();

  const capStrandsHeading = (cols: readonly VDTColumn[]): boolean => {
    if (!setup.resolved.headings.keepWithNext) return false;
    return cols.some((c, i) => {
      const last = c.blocks[c.blocks.length - 1];
      return c.bandCapped && last !== undefined && isFreeHeading(last) && !last.hidden
        && cols.slice(i + 1).some((next) => next.blocks.length > 0);
    });
  };
  for (const [capIndex, cols] of cappedBandColumns) {
    if (!spanPlacedInBand.has(capIndex)) continue;
    if (capClipsLines(cols) || capStrandsHeading(cols)) spanPlacedInBand.delete(capIndex);
  }
  doc.converged = true;
  doc.iterationCount = 1;
  if (joiningLetterSpacing.size > 0) joiningSpacingWarnings.set(doc, joiningLetterSpacingWarnings(doc, joiningLetterSpacing));
  if (dropCapNotes.size > 0 || doc.blocks.some((b) => b.dropCap)) dropCapWarningsByDoc.set(doc, dropCapWarnings(doc, dropCapNotes));
  if (textWrapNotes.length > 0 || columnsNotes.length > 0 || movedNotes.length > 0) textWrapWarningsByDoc.set(doc, [...textWrapNotes, ...columnsNotes, ...movedNotes]);
  if (composedNotes.length > 0) composedWarningsByDoc.set(doc, composedNotes);
  if (pendingJumps.length > 0) doc.pendingJumps = pendingJumps;
  if (carried) {
    stampCarriedSource(doc, carried, fenceEnd);
    carriedByDoc.set(doc, { carried, bodyOffset });
  }
  const ruleNotes = [...shortListWarnings(), ...openerFloatNotes, ...tocGroupWarnings(), ...headingClaimWarnings()];
  if (ruleNotes.length > 0) compositionWarningsByDoc.set(doc, ruleNotes);
  const { proposals: citingPageProposals, refused: citingPageRefused } = settleCitingPageFloats();
  if (defer) preHidePageOpeners(doc, headingLevels);

  let finalized = false;
  const finalize = (timed = false, targetDoc: VDTDocument = doc): void => {
    if (finalized) return;
    finalized = true;
    const t0 = timed ? perfNow() : 0;
    const d = targetDoc;
    // Keep this out of resolved settings. Shaping and hyphenation already
    // have their own language and a cache can retain this document.
    const edition = presentTag(deps.editionLocale);
    if (edition) d.editionLocale = edition;
    if (defer) clearPreHiddenOpeners(d);

  // A styled section's pages draw the column rule of its own layout where
  // that differs from the document's (EF-112); the renderers take the
  // document's on every other page.
  const docRule = setup.resolved.layout.columnRule;
  const docRuleWidthPx = dimensionToPx(docRule.lineWidth, dpi);
  for (const page of d.pages) {
    const layout = pageLayoutOf(page);
    if (!layout || layout === setup.resolved.layout || page.partInfo || standsAsMade(page)) continue;
    const rule = layout.columnRule;
    const lineWidthPx = dimensionToPx(rule.lineWidth, dpi);
    const same = rule.enabled === docRule.enabled
      && (!rule.enabled || (rule.color.hex === docRule.color.hex && lineWidthPx === docRuleWidthPx));
    if (!same) page.columnRule = { enabled: rule.enabled, color: rule.color.hex, lineWidthPx };
  }

  // The paper stock of the pages set from inside a `:::paper` run.
  const paperOfBlock = paperByBlock(contentBlocks, setup.resolved.colorPalette);
  if (paperOfBlock.some((p) => p !== undefined)) stampPagePaper(d.pages, paperOfBlock);

  // Stamp page-number info onto every page (including blank parity pages).
  const labels = buildPageLabels(d.pages.length, pageNumberSegments, setup.resolved.numerals);
  for (let i = 0; i < d.pages.length; i++) {
    const info = labels[i];
    if (!info) continue;
    const page = d.pages[i]!;
    // A page kept from the build before has its label (#1639).
    if (standsAsMade(page)) continue;
    page.pageNumberValue = info.value;
    page.pageLabel = info.label;
    page.pageNumberFormat = info.format;
  }
  // Composed-page identity (`::::page{id="…" label="…"}`, #2287): applied
  // before continuation marks, running heads, TOC and cross-references.
  stampComposedPageIdentity(d.pages);
  // Continuation marks with a page number (#917): the page the rest goes
  // on on, or comes from, now that pages are numbered.
  fillPageMarks(d.pages);
  const restarts = pageNumberSegments
    .filter((s, i) => i > 0 && s.startAt !== undefined && s.startPageIndex < d.pages.length)
    .map((s) => s.startPageIndex);
  if (restarts.length > 0) d.pageNumberRestarts = restarts;

  // Line numbers (#621): the lines of this pass counted where they landed,
  // before the running heads (whose palettes recolour them).
  buildLineNumbers(d, contentBlocks, continuation);

  // A resource's colours at a tint of a CMYK or spot entry print as that
  // entry's inks (#1471).
  addPrintColors(d, resourceTintColors(resources, setup.resolved.colorPalette, tintPaperOf(setup.resolved.page)));

  buildHeadersAndFooters(d, resourceById, {
    ...(deps.editionLocale && !presentTag(config?.locale) && !presentTag(config?.bodyText?.hyphenation?.locale)
      ? { editionLocale: deps.editionLocale } : {}),
    defaultHeader: config?.header === undefined,
    defaultFooter: config?.footer === undefined,
    // Where two palette entries share a base value, each kind of flow
    // colour follows its own settings under a part or section palette.
    // (The default resource types set no caption style of their own.)
    flowColorValues: (overrides) => flowColorValues(config, overrides, config?.resourceTypes),
    // Tints the configuration and the resources (a table cell's ground)
    // link to the palette at.
    ...(config?.page?.backgroundColor?.paletteId ? { pageColorLink: config.page.backgroundColor } : {}),
    paletteTints: [...new Set([...(config ? paletteTints(config) : []), ...paletteTints(resources)])],
    // `{firstMark.<style>}` / `{lastMark.<style>}`: a paragraph of a
    // `:::paragraphs` container marks the page with its leading bold run.
    paragraphMark: (idx) => {
      const styleId = paragraphContainers.byBlock[idx]?.styleId;
      const block = contentBlocks[idx];
      if (styleId === undefined || block?.type !== 'paragraph') return undefined;
      const text = leadingBoldText(block.spans);
      return text.length > 0 ? { styleId, text } : undefined;
    },
  });
  // The line numbers of code listings (#624), in the same slot, after the
  // margin numbers' palette pass: they keep `codeStyle.lineNumberColor`.
  if (codeBoxes.wrapped) buildCodeLineNumbers(d);
  // Die-cuts (#1565): the holes and outline of each page's leaf, the cut
  // elements of the templates lifted out of their decoration.
  stampDieCuts(d, contentBlocks);
  // Explicit `:::space` and `:::pagebreak` directives before each block (#2109).
  stampDirectives(d, contentBlocks);

  // Vertical pages: the axis each font's upright characters turn about.
  if (d.pages.some((p) => pageIsVertical(p) || p.composed?.frames.some((f) => f.writingMode === 'vertical-rl'))) stampCentralBaselines(d);
  // Right-to-left pages: lines advance through the mirrored flow in the
  // reverse of their visual order.
  if (d.pages.some((p) => pageIsMirrored(p))) {
    orientLinesToFrames(d, mayHaveChipBlocks(d, contentBlocks, footnoteDefs, carried));
  }
  // Figure labels (#860): where each one is painted, for the source map.
  stampFigureLabelRects(d);
  // Pictures scaled to the room of their slot (#626), at the block citing them.
  const shrunk = floatShrinkWarnings(d, (idx) => {
    const b = contentBlocks[idx];
    return b ? { start: b.sourceStart + bodyOffset, end: b.sourceEnd + bodyOffset } : undefined;
  });
  // Pictures whose column holds them under half their print size (#901).
  const belowPrint = pictureBelowPrintSizeWarnings(d, givenResources, (idx) => {
    const b = contentBlocks[idx];
    return b ? { start: b.sourceStart + bodyOffset, end: b.sourceEnd + bodyOffset } : undefined;
  });
  // Diagrams written as code (#1958): what reading and drawing them met.
  const diagramNotes = diagramWarnings(d, (idx, id) => {
    const b = contentBlocks.find((c) => c.diagram?.id === id) ?? contentBlocks[idx];
    return b ? { start: b.sourceStart + bodyOffset, end: b.sourceEnd + bodyOffset } : undefined;
  });
  // Formulas a screen reader will not get whole (#1959).
  const hasMath = carried !== undefined || hasMathBlocks(contentBlocks, footnoteDefs);
  const mathNotes = mathWarnings(d, (idx) => {
    const b = contentBlocks[idx];
    return b ? { start: b.sourceStart + bodyOffset, end: b.sourceEnd + bodyOffset } : undefined;
  }, hasMath);
  // Resources whose caption prints the label alone (#1151).
  const lonely = emptyCaptionWarnings(d, (idx) => {
    const b = contentBlocks[idx];
    return b ? { start: b.sourceStart + bodyOffset, end: b.sourceEnd + bodyOffset } : undefined;
  });
  // Stacks, citations and lone operators at a line edge in captions,
  // notes and table cells (#1542).
  const snippetEdges = snippetEdgeWarnings(d, (idx) => {
    const b = contentBlocks[idx];
    return b ? { start: b.sourceStart + bodyOffset, end: b.sourceEnd + bodyOffset } : undefined;
  });
  // Numbers wider than their line in captions, notes and cells (#1549).
  const snippetNumbers = snippetNumberWarnings(d, (idx) => {
    const b = contentBlocks[idx];
    return b ? { start: b.sourceStart + bodyOffset, end: b.sourceEnd + bodyOffset } : undefined;
  });
  // Floats set by hand that are not where their pin asks (#1494).
  const pins = floatPinWarnings(d, givenResources ?? [], pinnedFloats, (idx) => {
    const b = contentBlocks[idx];
    return b ? { start: b.sourceStart + bodyOffset, end: b.sourceEnd + bodyOffset } : undefined;
  });
  if (shrunk.length > 0 || belowPrint.length > 0 || lonely.length > 0 || pins.length > 0 || snippetEdges.length > 0 || snippetNumbers.length > 0 || diagramNotes.length > 0 || mathNotes.length > 0) {
    floatShrinkWarningsByDoc.set(d, [...shrunk, ...belowPrint, ...lonely, ...pins, ...snippetEdges, ...snippetNumbers, ...diagramNotes, ...mathNotes]);
  }
  if (timed && t0 > 0) perfTap()?.('pass.finish', perfNow() - t0);
  };

  return {
    citingPageProposals, citingPageRefused, finalize,
  };
}

/** Record explicit `:::space` lines and `:::pagebreak` directives onto the first
 *  fragment of the content block that follows them, for reflowable outputs (#2109). */
function stampDirectives(doc: VDTDocument, contentBlocks: readonly ContentBlock[]): void {
  const before = new Map<number, { spaceLines: number; pageBreak: boolean }>();
  let spaceLines = 0;
  let pageBreak = false;
  let seenContent = false;
  for (let i = 0; i < contentBlocks.length; i++) {
    const raw = contentBlocks[i]!;
    if (raw.type === 'directive') {
      if (raw.directiveName === 'space') {
        if (seenContent) spaceLines += spaceDirectiveLines(raw.directiveAttrs) ?? 1;
      } else if (raw.directiveName === 'pagebreak') {
        spaceLines = 0;
        if (seenContent) pageBreak = true;
      } else if (raw.directiveName === 'columnbreak') {
        spaceLines = 0;
      }
      continue;
    }
    if (raw.type === 'containerStart' || raw.type === 'containerEnd') {
      if (raw.containerName === 'part') { spaceLines = 0; pageBreak = false; }
      continue;
    }
    seenContent = true;
    if (spaceLines > 0 || pageBreak) {
      before.set(i, { spaceLines, pageBreak });
      spaceLines = 0;
      pageBreak = false;
    }
  }
  if (before.size === 0) return;
  for (const blk of doc.blocks) {
    if (blk.contentIndex === undefined || blk.footnoteNote !== undefined || blk.type === 'callout') continue;
    if (/-cont-\d+$/.test(blk.id)) continue;
    const entry = before.get(blk.contentIndex);
    if (!entry) continue;
    if (entry.spaceLines > 0) blk.spaceBefore = entry.spaceLines;
    if (entry.pageBreak) blk.pageBreakBefore = true;
  }
}
