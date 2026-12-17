/**
 * Contiguous plain-paragraph batch pagination over `postext-layout` WASM
 * (`rust/crates/layout/src/paginate.rs`, #2408).
 *
 * Collects maximal runs of plain prose paragraphs that require no host-side
 * features (floats, footnotes, wraps, callouts, verse/colon lookahead, column
 * balancing hints, or hyphen-across-column retries), computes all page/column
 * splits and vertical cursor positions in one Rust WASM call, and materializes
 * the resulting `VDTBlock` slices with zero intermediate `LineIteration` churn.
 */

import {
  type ResolvedConfig,
  type VDTColumn,
  type VDTDocument,
  type VDTLine,
  type VDTPage,
  createVDTBlock,
} from '../../../vdt.js';
import type { ContentBlock } from '../../../parse/index.js';
import type { PassState } from './state.js';
import type { ParagraphContainerPlan } from '../../callouts/paragraphContainers.js';
import type { PartPlan } from '../../sections/parts.js';
import type { HeadingSectionPlan } from '../../sections/headingStyles.js';
import type { PlannedFloat } from '../../floats/floatPlacement.js';
import type { BlockMeasureContext, MeasuredContentBlock } from '../../blocks/measureContentBlock.js';
import { measureContentBlock } from '../../blocks/measureContentBlock.js';
import {
  type PlacementCursor,
  advanceToNextColumn,
  currentColumn,
  placeBlockInColumn,
  resetLinePositionsInPlace,
} from '../../blocks/placement.js';
import { applyStyleAttrs, nextNonMarkerBlock } from '../../blocks/buildHelpers.js';
import { raggedLooseLines } from '../../text/raggedLines.js';
import { regainsUnder, looseProbeOf } from '../passHelpers.js';
import { openColumnWraps } from '../../floats/textWrap.js';
import {
  BLK_FLAG_AVOID_ORPHANS,
  BLK_FLAG_AVOID_WIDOWS,
  BLK_FLAG_CAN_SPLIT,
  BLK_FLAG_SNAP_TOP_TO_GRID,
  BLOCK_F64_STRIDE,
  BLOCK_U32_STRIDE,
  SLICE_F64_STRIDE,
  SLICE_U32_STRIDE,
  paginateFlowRunWasm,
} from '../wasmLayout.js';

export interface FlowBatchDeps {
  state: PassState;
  resolved: ResolvedConfig;
  baselineGrid: number;
  doc: VDTDocument;
  pageWidthPx: number;
  pageHeightPx: number;
  bodyOffset: number;
  contentBlocks: ContentBlock[];
  footnoteDefs: ReadonlyMap<string, ContentBlock>;
  paragraphContainers: ParagraphContainerPlan;
  partPlan: PartPlan;
  sectionPlan: HeadingSectionPlan;
  floatsByFirstBlock: ReadonlyMap<number, unknown>;
  composedLaid: ReadonlySet<number>;
  pendingFloats: readonly PlannedFloat[];
  pendingSideBoxes: readonly unknown[];
  awaitingSideBoxes: readonly unknown[];
  citationGates: ReadonlyMap<string, unknown>;
  uncappedBottoms: ReadonlyMap<VDTColumn, number>;
  balanceExtraPx: ReadonlyMap<number, number> | undefined;
  balanceLooseness: ReadonlyMap<number, number> | undefined;
  balanceLooseBudget: ReadonlyMap<number, unknown> | undefined;
  bandCaps: ReadonlyMap<number, unknown> | undefined;
  cursor: PlacementCursor;
  freshPageFlowColumns: () => number;
  reservedOf: (col: VDTColumn) => { top: number; bottom: number };
  openerHeadSpacing: (col: VDTColumn, level: boolean) => number | undefined;
  underOpenerHeadFloat: (col: VDTColumn) => boolean;
  trailingHeadingRun: (col: VDTColumn) => number;
  sectionMeasureCtx: (style: ReturnType<HeadingSectionPlan['byBlock']['at']>) => BlockMeasureContext;
  stampBlockExtras: (blk: ReturnType<typeof createVDTBlock>, raw: ContentBlock) => void;
  onNewPage: (page: VDTPage) => void;
  flushPendingNumberingAtBoundary: () => void;
}

const MAX_BATCH = 64;
const scratchU32 = new Uint32Array(MAX_BATCH * BLOCK_U32_STRIDE);
const scratchF64 = new Float64Array(MAX_BATCH * BLOCK_F64_STRIDE);

interface StagedBlock {
  blockIdx: number;
  rawBlock: ContentBlock;
  measured: MeasuredContentBlock;
  lines: VDTLine[];
}

function hasAnyHyphenatedLine(lines: readonly VDTLine[]): boolean {
  for (let i = 0; i < lines.length; i++) if (lines[i]!.hyphenated === true) return true;
  return false;
}

export function createFlowBatch(deps: FlowBatchDeps) {
  const {
    state, resolved, baselineGrid, doc, pageWidthPx, pageHeightPx, bodyOffset,
    contentBlocks, footnoteDefs, paragraphContainers, partPlan, sectionPlan,
    floatsByFirstBlock, composedLaid, pendingFloats, pendingSideBoxes, awaitingSideBoxes,
    citationGates, uncappedBottoms, balanceExtraPx, balanceLooseness, balanceLooseBudget, bandCaps,
    cursor, freshPageFlowColumns, reservedOf, openerHeadSpacing, underOpenerHeadFloat, trailingHeadingRun,
    sectionMeasureCtx, stampBlockExtras, onNewPage, flushPendingNumberingAtBoundary,
  } = deps;

  // Quick chapter-level invariant check.
  const hasDieCuts = doc.config.dieCuts !== undefined;
  const staged: StagedBlock[] = [];

  /** Attempts to batch-paginate a contiguous run of plain paragraphs starting at
   *  `startIdx` via `postext-layout` WASM. Returns the number of content blocks
   *  consumed (`0` if the block at `startIdx` should take the standard JS loop). */
  const tryPlaceFlowRun = (startIdx: number): number => {
    if (hasDieCuts || footnoteDefs.size > 0 || (bandCaps && bandCaps.size > 0)) return 0;
    if (
      pendingFloats.length > 0 || pendingSideBoxes.length > 0
      || awaitingSideBoxes.length > 0 || citationGates.size > 0
      || state.pendingWrap !== null || state.inlineGapOwed !== null
      || state.pendingNumberingChange !== null || state.pendingPartBreak !== null
      || state.pendingPaperBreak || state.pendingComposedBreak !== false || state.pendingComicBreak
      || state.activeCap !== null
    ) return 0;

    const curCol = currentColumn(doc, cursor);
    const curPage = doc.pages[cursor.pageIndex]!;
    const colsPerPage = freshPageFlowColumns();
    if (
      curCol.kind !== 'text' || curCol.bandCapped || uncappedBottoms.has(curCol)
      || curPage.columns.length !== colsPerPage
      || Math.abs(curCol.bbox.height - state.contentArea.height) >= 0.01
      || reservedOf(curCol).top > 0 || reservedOf(curCol).bottom > 0
      || underOpenerHeadFloat(curCol) || trailingHeadingRun(curCol) > 0
      || (curCol.blocks.length === 0 && openerHeadSpacing(curCol, false) !== undefined)
      || openColumnWraps(curCol).length > 0 || (curCol.exclusions?.length ?? 0) > 0
    ) return 0;
    // Uniform columns on this page (same width & height, no side/span columns).
    for (let c = 0; c < colsPerPage; c++) {
      const col = curPage.columns[c]!;
      if (
        col.kind !== 'text' || col.bandCapped || uncappedBottoms.has(col)
        || Math.abs(col.bbox.width - curCol.bbox.width) > 0.5
        || Math.abs(col.bbox.height - state.contentArea.height) >= 0.01
        || reservedOf(col).top > 0 || reservedOf(col).bottom > 0
      ) return 0;
    }

    const colWidth = curCol.bbox.width;
    const blockMeasureCtx = sectionMeasureCtx(state.currentSection);
    const body = resolved.bodyText;
    const hyphenGuard = body.hyphenateAcrossColumns;
    const snapsTop = blockMeasureCtx.resolved.bodyText.snapTopToGrid;

    staged.length = 0;
    const limit = Math.min(contentBlocks.length, startIdx + MAX_BATCH);
    for (let k = startIdx; k < limit; k++) {
      if (
        composedLaid.has(k) || floatsByFirstBlock.has(k)
        || sectionPlan.byBlock[k] !== state.currentSection
        || partPlan.byBlock[k] !== undefined || paragraphContainers.byBlock[k] !== undefined
        || balanceExtraPx?.has(k) || balanceLooseness?.has(k) || balanceLooseBudget?.has(k)
      ) break;
      const raw = contentBlocks[k]!;
      if (
        raw.type !== 'paragraph' || raw.verse !== undefined || raw.toc !== undefined
        || raw.index !== undefined || raw.linkQr !== undefined || raw.editing
        || looseProbeOf(raw, bodyOffset) !== undefined
      ) break;
      const nextRaw = contentBlocks[k + 1];
      if (nextRaw?.type === 'mathDisplay' && resolved.math.keepWithLeadIn) break;
      const nextBlock = nextNonMarkerBlock(contentBlocks, k);
      if (nextBlock?.type === 'listItem' && body.keepColonWithList && /[:：︰﹕]\s*$/.test(raw.text)) break;
      if (nextBlock?.type === 'paragraph' && nextBlock.verse !== undefined) break;

      const measured = measureContentBlock(raw, k, colWidth, blockMeasureCtx);
      if (
        !measured || measured.kind.vdtType !== 'paragraph'
        || measured.dropCap !== undefined || measured.resourceBlock !== undefined
        || measured.code !== undefined || measured.measured.lines.length === 0
      ) break;
      const lines = raggedLooseLines(measured.measured.lines, measured.kind.style.textAlign);
      if (hyphenGuard !== true && hasAnyHyphenatedLine(lines)) break;

      staged.push({ blockIdx: k, rawBlock: raw, measured, lines: lines === measured.measured.lines ? lines : [...lines] });
    }

    const count = staged.length;
    if (count < 2) return 0;

    // Pack flat input buffers for Rust `paginate_flow_run`.
    const baseFlags = BLK_FLAG_CAN_SPLIT
      | (body.avoidWidows ? BLK_FLAG_AVOID_WIDOWS : 0)
      | (body.avoidOrphans ? BLK_FLAG_AVOID_ORPHANS : 0)
      | (snapsTop ? BLK_FLAG_SNAP_TOP_TO_GRID : 0);

    for (let i = 0; i < count; i++) {
      const s = staged[i]!;
      const st = s.measured.kind.style;
      const ub = i * BLOCK_U32_STRIDE;
      const fb = i * BLOCK_F64_STRIDE;
      scratchU32[ub] = s.lines.length;
      scratchU32[ub + 1] = baseFlags;
      scratchU32[ub + 2] = body.widowMinLines;
      scratchU32[ub + 3] = body.orphanMinLines;
      scratchU32[ub + 4] = 0;
      scratchU32[ub + 5] = 0;
      scratchF64[fb] = st.lineHeightPx;
      scratchF64[fb + 1] = st.marginTopPx;
      scratchF64[fb + 2] = st.marginBottomPx;
      scratchF64[fb + 3] = body.widowPenalty;
      scratchF64[fb + 4] = body.orphanPenalty;
      scratchF64[fb + 5] = body.slackWeight;
    }

    const res = paginateFlowRunWasm({
      blockCount: count,
      blocksU32: scratchU32,
      blocksF64: scratchF64,
      colHeight: state.contentArea.height,
      baselineGrid,
      bodyLineHeight: blockMeasureCtx.bodyStyle.lineHeightPx,
      colsPerPage,
      pageIndex: cursor.pageIndex,
      colIndex: cursor.columnIndex,
      usedHeight: curCol.bbox.height - curCol.availableHeight,
      pendingSpacing: state.pendingSpacing,
      blocksInCol: curCol.blocks.length,
      trailingHeadings: 0,
      regainsUnder: regainsUnder(curCol),
    });
    if (!res || res.blocksConsumed === 0) return 0;

    // Materialize Rust slices directly onto pages & columns.
    const su = res.slicesU32;
    const sf = res.slicesF64;
    const baseBlockId = state.blockIdCounter;
    for (let sIdx = 0; sIdx < res.sliceCount; sIdx++) {
      const uo = sIdx * SLICE_U32_STRIDE;
      const fo = sIdx * SLICE_F64_STRIDE;
      const localBlock = su[uo]!;
      const partIndex = su[uo + 1]!;
      const targetPage = su[uo + 2]!;
      const targetCol = su[uo + 3]!;
      const startLine = su[uo + 4]!;
      const endLine = su[uo + 5]!;
      const spacingBefore = sf[fo + 1]!;
      const blockHeight = sf[fo + 3]!;

      while (cursor.pageIndex < targetPage || (cursor.pageIndex === targetPage && cursor.columnIndex < targetCol)) {
        advanceToNextColumn(doc, cursor, state.geomResolved, state.contentArea, pageWidthPx, pageHeightPx, onNewPage);
      }
      const col = currentColumn(doc, cursor);
      if (spacingBefore !== 0) col.availableHeight -= spacingBefore;

      const item = staged[localBlock]!;
      const style = item.measured.kind.style;
      const id = `block-${baseBlockId + localBlock}`;
      const partId = partIndex === 0 ? id : `${id}-cont-${partIndex}`;
      const sliceLines = startLine === 0 && endLine === item.lines.length
        ? item.lines
        : item.lines.slice(startLine, endLine);

      const blk = createVDTBlock(partId, 'paragraph', style.fontString, style.color, style.textAlign);
      applyStyleAttrs(blk, style);
      if (item.measured.letterSpacingPx !== undefined) blk.letterSpacing = item.measured.letterSpacingPx;
      if (item.measured.runtTracking !== undefined) blk.runtFix = { tracking: item.measured.runtTracking };
      blk.contentIndex = item.blockIdx;
      stampBlockExtras(blk, item.rawBlock);
      blk.lines = resetLinePositionsInPlace(sliceLines, style.lineHeightPx);
      blk.dirty = false;
      blk.snappedToGrid = false;
      if (sliceLines.length > 0) {
        blk.sourceStart = sliceLines[0]!.sourceStart ?? item.rawBlock.sourceStart + bodyOffset;
        blk.sourceEnd = sliceLines[sliceLines.length - 1]!.sourceEnd ?? item.rawBlock.sourceEnd + bodyOffset;
      }
      blk.sourceMap = item.measured.absoluteSourceMap;
      blk.plainPrefixLen = item.measured.prefixLen;

      placeBlockInColumn(blk, blockHeight, col, cursor);
      doc.blocks.push(blk);
    }

    state.blockIdCounter = baseBlockId + res.blocksConsumed;
    state.pendingSpacing = res.cursor.pendingSpacing;
    flushPendingNumberingAtBoundary();
    return res.blocksConsumed;
  };

  return { tryPlaceFlowRun };
}
