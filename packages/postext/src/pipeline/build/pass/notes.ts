// Footnotes and sidenotes: their measures, the room the flow reserves for
// them, chapter-end notes and setting them in their columns.
// Part of the placement pass (pass.ts), split out of it in #1276.
import { BuildCancelledError } from '../passTypes.js';
import { type DropCapNote, type BlockMeasureContext, type MeasuredContentBlock, measureContentBlock } from '../../blocks/measureContentBlock.js';
import { resolveParagraphStyle, type BlockStyle } from '../../styles.js';
import { footnoteParagraphStyle, noteContentBlock, noteNumberPositionOf, footnoteIdsOfLines, type FootnoteNumbering } from '../../references/footnotes.js';
import { dimensionToPx } from '../../../units.js';
import { lineBaselineOffset } from '../../../measure/vertical.js';
import { type VDTColumn, type VDTPage, type VDTLine, type VDTBlock, createBoundingBox, createVDTBlock, type ResolvedConfig, type VDTDocument } from '../../../vdt.js';
import { createPageWithColumns, nextFlowColumn, resetLinePositions, type PlacementCursor } from '../../blocks/placement.js';
import { trueBottom } from '../../floats/floatSlots.js';
import { uncapBand } from '../../columns/bandCaps.js';
import { applyStyleAttrs } from '../../blocks/buildHelpers.js';
import { raggedLooseLines } from '../../text/raggedLines.js';
import { resolvedDirection } from '../../config.js';
import type { MeasurementCache } from '../../../measure/index.js';
import type { HeadingLevelResolver } from '../../sections/headingStyles.js';
import type { CaptionCitations } from '../../references/citations.js';
import type { ContentBlock } from '../../../parse/index.js';
import type { AnchorRefContext } from '../../resources/resourceLayout.js';
import type { Resource, ResourceType } from '../../../types.js';
import type { ResourceNumberingMap } from '../../resources/resourceNumbering.js';
import type { OrderedListMetrics } from '../../text/lists.js';
import type { PassState } from './state.js';
import { passTape } from '../passTape.js';
import { standsAsMade } from '../passMade.js';
import { type NotePiece, type NoteQueue, remainingNotes, takeNoteRows } from './noteContinuation.js';

/** What createNotes takes from the pass. */
export interface NotesDeps {
  shouldCancel: (() => boolean) | undefined;
  cache: MeasurementCache | undefined;
  resolved: ResolvedConfig;
  headingLevels: HeadingLevelResolver;
  dpi: number;
  doc: VDTDocument;
  pageIndexOffset: number;
  pageWidthPx: number;
  pageHeightPx: number;
  markdownBody: string;
  bodyOffset: number;
  captionCitations: Map<string, CaptionCitations> | undefined;
  footnoteDefs: Map<string, ContentBlock>;
  footnoteNumbering: FootnoteNumbering;
  anchorRefContext: AnchorRefContext | undefined;
  contentBlocks: ContentBlock[];
  headingPrefixes: (string | undefined)[];
  headingNumbers: (number | undefined)[];
  resources: Resource[];
  resourceTypes: ResourceType[];
  resourceNumbering: ResourceNumberingMap;
  resourceById: Map<string, Resource>;
  resourceTypeById: Map<string, ResourceType>;
  resourceNumberById: Map<string, string>;
  bodyStyle: BlockStyle;
  blockquoteStyle: BlockStyle;
  listLevelIndentsPx: number[];
  orderedMetrics: OrderedListMetrics;
  orderedLevelIndentsPx: number[];
  floatedIds: Set<string>;
  cursor: PlacementCursor;
  uncappedBottoms: Map<VDTColumn, number>;
  state: PassState;
}

export function createNotes(deps: NotesDeps) {
  const {
    cache, resolved, headingLevels, dpi, doc, pageIndexOffset, pageWidthPx, pageHeightPx,
    markdownBody, bodyOffset, captionCitations, footnoteDefs, footnoteNumbering, anchorRefContext,
    contentBlocks, headingPrefixes, headingNumbers, resources, resourceTypes, resourceNumbering,
    resourceById, resourceTypeById, resourceNumberById, bodyStyle, blockquoteStyle,
    listLevelIndentsPx, orderedMetrics, orderedLevelIndentsPx, floatedIds, cursor, uncappedBottoms,
    state
  } = deps;
  /** Boxes that left the flow this pass (side column, float band, fixed),
   *  by the content index of their opening marker (see `leftFlow`). */
  const calloutsOutOfFlow = new Set<number>();
  /** Blocks whose style tracks text of a joining script, which is set
   *  untracked (see `BlockMeasureContext.joiningLetterSpacing`). */
  const joiningLetterSpacing = new Set<number>();
  /** Paragraphs whose drop cap could not be set as configured (#623). */
  const dropCapNotes = new Map<number, DropCapNote>();
  // Everything per-block measurement needs that is constant for this pass.
  const measureCtx: BlockMeasureContext = {
    resolved,
    headingLevels,
    bodyStyle,
    blockquoteStyle,
    headingPrefixes,
    headingNumbers,
    listLevelIndentsPx,
    orderedLevelIndentsPx,
    orderedMetrics,
    resourceById,
    resourceTypeById,
    resourceNumberById,
    contentBlocks,
    cache,
    bodyOffset,
    source: markdownBody,
    resources,
    resourceTypes,
    resourceNumbering,
    ...(captionCitations ? { captionCitations } : {}),
    floatedIds,
    leftFlow: calloutsOutOfFlow,
    joiningLetterSpacing,
    dropCapNotes,
    ...(footnoteNumbering.numbers.size > 0 ? { footnoteNumbers: footnoteNumbering.numbers } : {}),
    ...(anchorRefContext ? { anchorRefs: anchorRefContext } : {}),
  };

  // --- Footnotes at the column foot (`footnotes.placement: 'column'`) ------
  // A text block placed in a column reserves, at the column's foot, the
  // notes its lines cite for the first time: the column's box shrinks by
  // their height (as a bottom float band shrinks it), so the text above
  // keeps its positions and the grid. The flow counts that height before it
  // places lines (`notesPrefixCost`), so the line citing a note and the note
  // share a column. The notes are set in their reserved room once the pass
  // is placed (`setColumnNotes`).
  //
  // Sidenotes on the spread (`placement: 'spread'`, 傍注, JLReq §4.2.6; a
  // vertical document's: a horizontal one resolves to `'column'`) use the
  // same room, at the foot of the flow, which on a vertical page is its
  // left end, the fore edge of a right-bound book's odd page. A spread is
  // an even book page and the odd page after it. The notes cited on the
  // odd page are reserved there as column notes; the ones cited on the
  // even page wait for the odd page (`spreadDeferred`) and are reserved at
  // the foot of its first column of text before anything it cites. A note
  // that would leave the odd page without room for a line of its own text
  // stays on the even page, at its foot (the overflow JLReq sends there);
  // a line on the odd page whose notes no longer fit moves on, as any
  // line with column notes does, to the next spread.
  const spreadNotes = resolved.footnotes.placement === 'spread' && footnoteNumbering.numbers.size > 0;
  const columnNotes = (resolved.footnotes.placement === 'column' || spreadNotes) && footnoteNumbering.numbers.size > 0;
  const noteStyle = columnNotes ? resolveParagraphStyle(footnoteParagraphStyle(resolved), resolved) : bodyStyle;
  const noteSpaceAbovePx = dimensionToPx(resolved.footnotes.spaceAbove, dpi, bodyStyle.fontSizePx);
  const noteSpaceBelowRulePx = dimensionToPx(resolved.footnotes.spaceBelowRule, dpi, bodyStyle.fontSizePx);
  const noteRulePx = resolved.footnotes.separator.enabled ? dimensionToPx(resolved.footnotes.separator.lineWidth, dpi) : 0;
  /** The separator zone above a column's first note. */
  const noteHeadPx = noteSpaceAbovePx + noteRulePx + noteSpaceBelowRulePx;
  /** Space between two notes. */
  const noteGapPx = Math.max(0, noteStyle.marginBottomPx);
  /** Notes set (reserved) in this pass: a note is set once, where it is
   *  first cited. */
  const placedNotes = new Set<string>();
  const noteMeasures = new Map<string, MeasuredContentBlock | null>();
  const measureNote = (id: string, width: number): MeasuredContentBlock | null => {
    const key = `${id}@${width.toFixed(2)}`;
    let m = noteMeasures.get(key);
    if (m === undefined) {
      const number = footnoteNumbering.numbers.get(id) ?? '?';
      m = measureContentBlock(noteContentBlock(footnoteDefs.get(id), id, number, noteNumberPositionOf(resolved.footnotes, resolved.layout.writingMode === 'vertical-rl'), resolved.footnotes.numberGap), 0, width, measureCtx, { styleOverride: noteStyle });
      noteMeasures.set(key, m);
    }
    return m;
  };
  const noteHeight = (id: string, width: number): number =>
    Math.max(1, measureNote(id, width)?.measured.lines.length ?? 1) * noteStyle.lineHeightPx;
  /** The notes of a column: ids in order, and the room reserved for them,
   *  one slot per reservation (page coordinates). */
  const columnNotesOf = new Map<VDTColumn, { ids: string[]; pieces?: Map<string, NotePiece>; slots: { top: number; height: number; ids: string[] }[] }>();
  const columnOfNotes = new Map<VDTColumn, VDTPage>();
  /** Height `ids` (not yet set) add to `col`'s foot: the separator zone
   *  when the column has no note yet, the notes and the gaps between. */
  const notesCost = (col: VDTColumn, ids: readonly string[]): number => {
    if (ids.length === 0) return 0;
    const first = !columnNotesOf.has(col);
    let h = first ? noteHeadPx : 0;
    ids.forEach((id, i) => {
      if (!first || i > 0) h += noteGapPx;
      h += noteHeight(id, col.bbox.width);
    });
    return h;
  };
  /** Sidenotes cited on the even page of a spread, waiting for its odd
   *  page (`spreadDeferredPage`, a page index) or the first page after it
   *  the flow sets text on. */
  const spreadDeferred: string[] = [];
  let spreadDeferredPage = -1;
  /** Notes cited by blocks set outside the flow (the paragraphs of a box,
   *  inline, floated or fixed): they wait for the next text the flow
   *  places, and go to the foot of its column, in citation order — when
   *  that is the column of the block citing them (see
   *  `settleStrandedNotes`). */
  const pendingNotes: string[] = [];
  /** The block citing each pending note. */
  const pendingCiter = new Map<string, VDTBlock>();
  /** How far `doc.blocks` was read for such citations. */
  let notesScanned = 0;
  passTape().variable('notes.spreadDeferredPage', () => spreadDeferredPage, (v) => { spreadDeferredPage = v; });
  passTape().variable('notes.notesScanned', () => notesScanned, (v) => { notesScanned = v; });
  const collectPendingNotes = (): void => {
    for (; notesScanned < doc.blocks.length; notesScanned++) {
      const block = doc.blocks[notesScanned]!;
      for (const id of footnoteIdsOfLines(block.lines)) {
        if (!placedNotes.has(id) && !pendingNotes.includes(id) && !spreadDeferred.includes(id)) {
          pendingNotes.push(id);
          pendingCiter.set(id, block);
        }
      }
    }
  };
  // A column shortened by a band cap can use the space beneath
  // the cut as well. Test the same limit for stranded and final notes.
  const noteRoom = (col: VDTColumn): number => {
    const capped = uncappedBottoms.get(col);
    const underCut = capped === undefined ? 0 : Math.max(0, capped - (col.bbox.y + col.bbox.height));
    return col.availableHeight + underCut;
  };
  const fitsUnderText = (col: VDTColumn, ids: readonly string[]): boolean => notesCost(col, ids) <= noteRoom(col) + 0.01;
  /** The pending notes cited in a column of the body other than column
   *  `colIndex` of the page at `pageIndex`, where the flow sets its next
   *  text: a box's, when the box filled its column or a chapter boundary
   *  follows it. They go to the foot of the column the citing block stands
   *  in, when they fit under what it holds, not to a later column, page or
   *  chapter (#1369); the others wait for the text, as before. */
  const settleStrandedNotes = (pageIndex: number, colIndex: number): void => {
    if (!columnNotes || spreadNotes || pendingNotes.length === 0) return;
    const groups = new Map<VDTColumn, { page: VDTPage; ids: string[]; anchor: number }>();
    for (const id of pendingNotes) {
      const b = pendingCiter.get(id);
      if (!b || b.pageIndex < 0 || (b.pageIndex === pageIndex && b.columnIndex === colIndex)) continue;
      const page = doc.pages[b.pageIndex];
      const col = page?.columns[b.columnIndex];
      if (!page || !col || col.kind === 'span' || col.kind === 'side') continue;
      const group = groups.get(col) ?? { page, ids: [], anchor: b.contentIndex ?? 0 };
      group.ids.push(id);
      groups.set(col, group);
    }
    for (const [col, group] of groups) {
      if (!fitsUnderText(col, group.ids)) continue;
      for (const id of group.ids) pendingNotes.splice(pendingNotes.indexOf(id), 1);
      reserveNotes(group.page, col, group.ids, group.anchor);
    }
  };
  /** Whether the page at `pageIndex` opens its spread (an even book page),
   *  so the notes it cites go to the next page. */
  const opensSpread = (pageIndex: number): boolean => spreadNotes && (pageIndex + pageIndexOffset + 1) % 2 === 0;
  /** The sidenotes waiting for the page at `pageIndex`, if any. */
  const deferredFor = (pageIndex: number): string[] => (spreadDeferred.length > 0 && pageIndex >= spreadDeferredPage ? spreadDeferred : []);
  /** Height `ids` take at the foot of a column of `width` with no note
   *  yet: the separator zone, the notes and the gaps between. */
  const freshNotesCost = (ids: readonly string[], width: number): number => {
    let h = ids.length > 0 ? noteHeadPx : 0;
    ids.forEach((id, i) => { h += (i > 0 ? noteGapPx : 0) + noteHeight(id, width); });
    return h;
  };
  /** On the even page of a spread (`pageIndex`), `col` holding the text:
   *  which of `ids` (cited there, in order) wait for the odd page and which
   *  stay at this column's foot. Each waits while the notes waiting with it
   *  leave the odd page room for a line of text — measured on this column,
   *  which the odd page's matches; a note that does not stays here, and so
   *  do the ones after it. */
  const splitSpreadNotes = (pageIndex: number, col: VDTColumn, ids: readonly string[]): { wait: string[]; here: string[] } => {
    const already = spreadDeferredPage > pageIndex ? spreadDeferred : [];
    const wait = [...already];
    const here: string[] = [];
    const room = col.bbox.height + reservedHeight(col) - bodyStyle.lineHeightPx;
    for (const id of ids) {
      if (here.length === 0 && freshNotesCost([...wait, id], col.bbox.width) <= room + 0.01) wait.push(id);
      else here.push(id);
    }
    return { wait: wait.slice(already.length), here };
  };
  /** What the notes reserved at `col`'s foot took from it. */
  const reservedHeight = (col: VDTColumn): number => {
    const entry = columnNotesOf.get(col);
    return entry ? entry.slots.reduce((h, slot) => h + slot.height, 0) : 0;
  };
  /** `cost[k]`: the notes the first `k` of `lines` cite for the first time
   *  (after the pending ones) would add to `col`'s foot. Undefined when
   *  there are none. */
  const notesPrefixCost = (col: VDTColumn, lines: readonly VDTLine[]): number[] | undefined => {
    if (!columnNotes) return undefined;
    collectPendingNotes();
    const page = cursor.pageIndex;
    settleStrandedNotes(page, col.index);
    // Sidenotes waiting for this page are set first; on the even page of a
    // spread only the notes that stay on it cost room.
    const waiting = deferredFor(page);
    const ids: string[] = [...pendingNotes];
    let any = ids.length > 0 || waiting.length > 0;
    const even = opensSpread(page);
    // In a column a band cap cut, the notes are set under the cut, at the
    // column's true foot (`reserveNotes`): they cost the lines above the
    // cut only what reaches over it (#673). Charged whole, a paragraph
    // that cites a note and runs to the cut gave up the note's height
    // there, and a closing band ended that many lines short in the column
    // with the note.
    const cappedBottom = uncappedBottoms.get(col);
    const underCut = cappedBottom === undefined ? 0 : Math.max(0, cappedBottom - (col.bbox.y + col.bbox.height));
    const costOf = (): number => Math.max(0, notesCost(col, [...waiting, ...(even ? splitSpreadNotes(page, col, ids).here : ids)]) - underCut);
    const cost = [costOf()];
    for (const line of lines) {
      for (const seg of line.segments ?? []) {
        const id = seg.footnoteId;
        if (id !== undefined && !placedNotes.has(id) && !ids.includes(id) && !spreadDeferred.includes(id)) { ids.push(id); any = true; }
      }
      cost.push(costOf());
    }
    return any ? cost : undefined;
  };
  /** Reserve at the placed block's column foot the pending notes and the
   *  ones the block cites first (sidenotes: the ones waiting for this
   *  page first; on the even page of a spread, only the ones that stay). */
  const reserveCitedNotes = (placed: VDTBlock): void => {
    if (!columnNotes || placed.pageIndex < 0) return;
    collectPendingNotes();
    settleStrandedNotes(placed.pageIndex, placed.columnIndex);
    const waiting = deferredFor(placed.pageIndex);
    const cited = footnoteIdsOfLines(placed.lines).filter((id) => !placedNotes.has(id) && !pendingNotes.includes(id) && !spreadDeferred.includes(id));
    if (cited.length === 0 && pendingNotes.length === 0 && waiting.length === 0) return;
    const page = doc.pages[placed.pageIndex];
    const col = page?.columns[placed.columnIndex];
    if (!page || !col) return;
    // A spread may reserve these notes only when another paragraph or
    // page is placed. Preserve each caller across that deferral (#2671).
    for (const id of cited) pendingCiter.set(id, placed);
    const anchor = placed.contentIndex ?? 0;
    if (waiting.length > 0) reserveNotes(page, col, spreadDeferred.splice(0), anchor);
    const ids = [...pendingNotes.splice(0), ...cited];
    if (opensSpread(placed.pageIndex)) {
      const { wait, here } = splitSpreadNotes(placed.pageIndex, col, ids);
      spreadDeferred.push(...wait);
      spreadDeferredPage = placed.pageIndex + 1;
      if (here.length > 0) reserveNotes(page, col, here, anchor);
      return;
    }
    if (ids.length > 0) reserveNotes(page, col, ids, anchor);
  };
  // Keep the original one-slot path when the set fits. Only an
  // oversized reservation needs an explicit range for each piece.
  const carry: NoteQueue = { pieces: [], next: 0 };
  const fillNotes = (page: VDTPage, at: number): boolean => {
    if (deps.shouldCancel?.()) throw new BuildCancelledError();
    let progress = false;
    for (let i = at; i >= 0 && remainingNotes(carry); i = nextFlowColumn(page, i)) {
      const col = page.columns[i]!;
      if (col.kind === 'side' || col.kind === 'span') continue;
      const head = columnNotesOf.has(col) ? noteGapPx : noteHeadPx;
      const { pieces, height } = takeNoteRows(carry, col, noteRoom(col), head, noteGapPx, noteStyle.lineHeightPx);
      if (pieces.length > 0) {
        reserveSlot(page, col, pieces.map((piece) => piece.id), height, pieces);
        progress = true;
      }
      if (spreadNotes) break;
    }
    return progress;
  };
  const continueNotes = (page: VDTPage): void => {
    if (remainingNotes(carry)) fillNotes(page, 0);
  };
  const finishNotes = (): void => {
    while (remainingNotes(carry)) {
      const next = createPageWithColumns(doc.pages.length, state.geomResolved, state.contentArea, pageWidthPx, pageHeightPx, pageIndexOffset);
      if (!fillNotes(next, 0)) throw new RangeError('A footnote separator and one line must fit in an empty column.');
      doc.pages.push(next);
    }
  };
  const reserveNotes = (page: VDTPage, col: VDTColumn, ids: string[], anchor: number): void => {
    for (const id of ids) {
      placedNotes.add(id);
      noteAnchor.set(id, pendingCiter.get(id)?.contentIndex ?? anchor);
    }
    const waiting = remainingNotes(carry);
    const h = notesCost(col, ids);
    if (!waiting && h <= noteRoom(col) + 0.01) {
      reserveSlot(page, col, ids, h);
      return;
    }
    const width = col.bbox.width;
    for (const id of ids) {
      const end = Math.max(1, measureNote(id, width)?.measured.lines.length ?? 1);
      carry.pieces.push({ id, from: 0, end, width });
    }
    if (!waiting) fillNotes(page, col.index);
  };
  const reserveSlot = (page: VDTPage, col: VDTColumn, ids: string[], h: number, pieces?: NotePiece[]): void => {
    let bottom: number;
    const capped = uncappedBottoms.get(col);
    if (capped !== undefined) {
      // A column a band cap cut: the notes go under the cut, at the true
      // foot, as a bottom float does; the cut moves up only when they reach
      // above it.
      bottom = capped;
      uncappedBottoms.set(col, capped - h);
      const overlap = col.bbox.y + col.bbox.height - (capped - h);
      if (overlap > 0) {
        col.bbox.height = Math.max(0, col.bbox.height - overlap);
        col.availableHeight = Math.max(0, col.availableHeight - overlap);
      }
    } else {
      bottom = col.bbox.y + col.bbox.height;
      col.bbox.height = Math.max(0, col.bbox.height - h);
      col.availableHeight = Math.max(0, col.availableHeight - h);
    }
    let entry = columnNotesOf.get(col);
    if (!entry) {
      entry = { ids: [], slots: [] };
      columnNotesOf.set(col, entry);
      columnOfNotes.set(col, page);
    }
    entry.ids.push(...ids);
    entry.slots.push({ top: bottom - h, height: h, ids });
    if (pieces) {
      entry.pieces ??= new Map();
      for (const piece of pieces) entry.pieces.set(piece.id, piece);
    }
  };
  /** The top of the room reserved for notes in `col` under `y` (page
   *  coordinates), if any: what a page-span float hugging the closing text
   *  (`hugClosingText`) must stay under (#1367). */
  const notesTopUnder = (col: VDTColumn, y: number): number | undefined => {
    const slots = columnNotesOf.get(col)?.slots.filter((s) => s.top >= y - 0.5);
    return slots && slots.length > 0 ? Math.min(...slots.map((s) => s.top)) : undefined;
  };
  /** Move the room reserved for notes in `col` under `y` by `dy`: the
   *  notes go up with the float they stand on. */
  const shiftNotesUnder = (col: VDTColumn, y: number, dy: number): void => {
    for (const slot of columnNotesOf.get(col)?.slots ?? []) if (slot.top >= y - 0.5) slot.top += dy;
  };
  /** A final inset has already spent its column height. Keep the
   *  chosen cuts and test the remaining space just as a following
   *  body line would (#2673). Deferred sidenotes on the opening
   *  page of a spread stay there if they fit (JLReq §4.2.6). */
  const reserveLeftoverNotes = (): void => {
    reserveFinalCalls();
    finishNotes();
  };
  const reserveFinalCalls = (): void => {
    if (!columnNotes) return;
    collectPendingNotes();
    settleStrandedNotes(cursor.pageIndex, cursor.columnIndex);
    if (pendingNotes.length === 0 && spreadDeferred.length === 0) return;
    const page = doc.pages[cursor.pageIndex];
    if (!page) return;
    const ids = [...spreadDeferred.splice(0), ...pendingNotes.splice(0)];
    const anchor = contentBlocks.length - 1;
    const current = page.columns[cursor.columnIndex];
    if (current && remainingNotes(carry)) {
      // Append these calls before draining the previous definition.
      // Opening a page for them here would leave it entirely blank.
      reserveNotes(page, current, ids, anchor);
      return;
    }
    let empty: VDTColumn | undefined;
    for (let i = cursor.columnIndex; i >= 0; i = nextFlowColumn(page, i)) {
      const col = page.columns[i];
      if (col && col.kind !== 'side' && col.kind !== 'span' && fitsUnderText(col, ids)) {
        reserveNotes(page, col, ids, anchor);
        return;
      }
      // A set taller than a fresh column can start in a free lane
      // on this sheet. Prefer an intact placement if one exists.
      if (col && col.kind !== 'side' && col.kind !== 'span' && !col.blocks.length && !columnNotesOf.has(col)
        && noteRoom(col) + 0.01 >= noteHeadPx + noteStyle.lineHeightPx) empty ??= col;
      if (spreadNotes) break;
    }
    if (empty) {
      reserveNotes(page, empty, ids, anchor);
      return;
    }
    // A spread carries the whole set to the next page. Keep the
    // earlier deferred calls ahead of any that came from the box.
    const next = createPageWithColumns(doc.pages.length, state.geomResolved, state.contentArea, pageWidthPx, pageHeightPx, pageIndexOffset);
    doc.pages.push(next);
    if (next.columns[0]) reserveNotes(next, next.columns[0], ids, anchor);
  };
  /** `chapterEnd`: move the run of note paragraphs that closes a column
   *  down to the column's true foot (under a band cap's cut, above any
   *  bottom float band). */
  const dropChapterEndNotes = (): void => {
    for (const page of doc.pages) {
      // A page kept from the build before has its notes where they go.
      if (standsAsMade(page)) continue;
      for (const col of page.columns) {
        const blocks = col.blocks;
        let first = blocks.length;
        while (first > 0 && blocks[first - 1]!.footnoteNote !== undefined) first--;
        if (first === blocks.length) continue;
        const run = blocks.slice(first);
        const last = run[run.length - 1]!;
        const lastLine = last.lines[last.lines.length - 1];
        const foot = lastLine ? lastLine.bbox.y + lastLine.bbox.height : last.bbox.y + last.bbox.height;
        const d = trueBottom(col, uncappedBottoms) - foot;
        if (d < 0.5) continue;
        // A column of a band cut level (the closing band's trailing cap)
        // takes its true foot back: the notes stand under the cut, and the
        // column's box must still hold them, or the renderers clip them
        // and the cap reads as one that ran past its cut and is dropped,
        // leaving the band uneven (#1363). Its text stays where the cut
        // set it.
        if (uncappedBottoms.has(col)) uncapBand([col], uncappedBottoms);
        for (const b of run) {
          b.bbox = createBoundingBox(b.bbox.x, b.bbox.y + d, b.bbox.width, b.bbox.height);
          for (const line of b.lines) {
            line.bbox = createBoundingBox(line.bbox.x, line.bbox.y + d, line.bbox.width, line.bbox.height);
            line.baseline += d;
          }
        }
      }
    }
  };
  /** `chapterEnd`: the separator rule over the notes of each column, set
   *  in the space above them (`spaceBelowRule` over the first note). */
  const ruleChapterEndNotes = (): void => {
    const sep = resolved.footnotes.separator;
    if (!sep.enabled || sep.width <= 0 || noteRulePx <= 0) return;
    const color = sep.color?.hex ?? resolved.footnotes.color?.hex ?? bodyStyle.color;
    for (const page of doc.pages) {
      if (standsAsMade(page)) continue;
      for (const col of page.columns) {
        const at = col.blocks.findIndex((b, i) => b.footnoteNote !== undefined && col.blocks[i - 1]?.footnoteNote === undefined);
        if (at < 0) continue;
        const notes = col.blocks.slice(at).filter((b) => b.footnoteNote !== undefined);
        const firstLine = notes[0]!.lines[0];
        if (!firstLine) continue;
        const top = firstLine.bbox.y - noteSpaceBelowRulePx - noteRulePx;
        const last = notes[notes.length - 1]!;
        (page.footnoteAreas ??= []).push({
          columnIndex: col.index,
          bbox: createBoundingBox(col.bbox.x, top, col.bbox.width, last.bbox.y + last.bbox.height - top),
          noteIds: notes.map((b) => b.footnoteNote!),
          rule: { x: col.bbox.x, y: top + noteRulePx / 2, width: col.bbox.width * sep.width, lineWidthPx: noteRulePx, color },
        });
      }
    }
  };
  /** Content index of the block citing each note (reading order). */
  const noteAnchor = new Map<string, number>();
  passTape().track('notes', { calloutsOutOfFlow, joiningLetterSpacing, dropCapNotes, placedNotes, columnNotesOf, columnOfNotes, spreadDeferred, pendingNotes, pendingCiter, noteAnchor, carry });
  /** Set the notes in the room reserved for them: the reservations of a
   *  column that touch (the usual case) make one stack in citation order
   *  under the separator; a float band set between two leaves each its own
   *  room. */
  const setColumnNotes = (): void => {
    for (const [col, entry] of columnNotesOf) {
      const page = columnOfNotes.get(col)!;
      // A page kept from the build before has its notes (#1639).
      if (standsAsMade(page)) continue;
      const regions: { top: number; bottom: number; ids: string[] }[] = [];
      for (const slot of entry.slots) {
        const last = regions[regions.length - 1];
        if (last && Math.abs(slot.top + slot.height - last.top) < 0.5) {
          last.top = slot.top;
          last.ids.push(...slot.ids);
        } else {
          regions.push({ top: slot.top, bottom: slot.top + slot.height, ids: [...slot.ids] });
        }
      }
      const x = col.bbox.x;
      const width = col.bbox.width;
      regions.forEach((region, r) => {
        let y = region.top;
        if (r === 0) {
          const sep = resolved.footnotes.separator;
          const rule = sep.enabled && sep.width > 0 && noteRulePx > 0
            ? {
                x,
                y: y + noteSpaceAbovePx + noteRulePx / 2,
                width: width * sep.width,
                lineWidthPx: noteRulePx,
                color: sep.color?.hex ?? noteStyle.color,
              }
            : undefined;
          (page.footnoteAreas ??= []).push({
            columnIndex: col.index,
            bbox: createBoundingBox(x, region.top, width, region.bottom - region.top),
            noteIds: entry.ids,
            ...(rule ? { rule } : {}),
          });
          y += noteHeadPx;
        }
        region.ids.forEach((id, i) => {
          if (r > 0 || i > 0) y += noteGapPx;
          const piece = entry.pieces?.get(id);
          const m = measureNote(id, piece?.width ?? width);
          if (!m) return;
          const name = piece?.from ? `fnc-${piece.from}-${id}` : `fn-${id}`;
          const blk = createVDTBlock(name, 'paragraph', noteStyle.fontString, noteStyle.color, noteStyle.textAlign);
          applyStyleAttrs(blk, noteStyle);
          // The tracking the note was measured with (a runt taken up by
          // setting it one line shorter, #662): painted with it too.
          if (m.letterSpacingPx !== undefined) blk.letterSpacing = m.letterSpacingPx;
          if (m.runtTracking !== undefined) blk.runtFix = { tracking: m.runtTracking };
          const lines = piece ? m.measured.lines.slice(piece.from, piece.end) : m.measured.lines;
          // Subtracting a far-away measured row from its baseline can lose
          // precision. Translate the font axis once at its actual position.
          const axis = piece && lineBaselineOffset(noteStyle.lineHeightPx, noteStyle.fontString);
          blk.lines = resetLinePositions(raggedLooseLines(lines, noteStyle.textAlign), noteStyle.lineHeightPx).map((line) => ({
            ...line,
            bbox: createBoundingBox(line.bbox.x + x, line.bbox.y + y, line.bbox.width, line.bbox.height),
            ...(line.measure ? { measure: { ...line.measure, x: line.measure.x + x } } : {}),
            baseline: axis === undefined ? line.baseline + y : (line.bbox.y + y) + axis,
          }));
          const h = blk.lines.length * noteStyle.lineHeightPx;
          blk.bbox = createBoundingBox(x, y, width, h);
          blk.pageIndex = page.index;
          blk.columnIndex = col.index;
          blk.contentIndex = noteAnchor.get(id) ?? 0;
          blk.footnoteNote = id;
          if (m.contentBlock.direction !== undefined && m.contentBlock.direction !== resolvedDirection(resolved)) blk.direction = m.contentBlock.direction;
          blk.dirty = false;
          blk.snappedToGrid = false;
          if (blk.lines.length > 0) {
            blk.sourceStart = blk.lines[0]!.sourceStart;
            blk.sourceEnd = blk.lines[blk.lines.length - 1]!.sourceEnd;
          }
          blk.sourceMap = m.absoluteSourceMap;
          blk.plainPrefixLen = m.prefixLen;
          (page.floats ??= []).push(blk);
          doc.blocks.push(blk);
          y += h;
        });
      });
    }
  };
  return {
    calloutsOutOfFlow, joiningLetterSpacing, dropCapNotes, measureCtx, notesPrefixCost,
    reserveCitedNotes, continueNotes, reserveLeftoverNotes, dropChapterEndNotes, ruleChapterEndNotes,
    setColumnNotes, notesTopUnder, shiftNotesUnder
  };
}
