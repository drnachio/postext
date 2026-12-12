import { clearLightLayer, syncBackdropMarks } from './backdrop.js';
import type { VDTBlock, VDTDocument, ResolvedDebugConfig } from 'postext';
import { comicBalloonMatrix, findLooseLines, pageComics, resourceBlockRectToPage } from 'postext';
import type { ResourceSelection } from '../../../context/SandboxContext.js';
import { getSvgTextIndex } from '../../../controls/media/svgTextIndex.js';
import { svgSourceOffsetToCaret, svgSourceRangeToBoxes, type SvgCharBox } from '../../../controls/media/svgSource.js';
import { SVG_NS } from './dom.js';
import { caretPlaceInLine, lineEndSpaceAdvance, spaceWidth, plainRangeInLine, sourceToPlainIndex } from './geometry.js';
import { bandCaretTitles, bandLineBoxes, bandLineEnd, bandPrefixX, bandSourceToPlain, bandTitleBlocks, bandTitleOwner, isHiddenUnderBand } from './bandTitle.js';
import { blockFrameMatrix, type FrameAffine } from '../../composed/frameHit.js';
import { glyphMarks } from './glyphMarks.js';
import { stackMarks } from './stackMarks.js';
import { documentShapingLanguage } from '../../../controls/language/measureLanguage.js';
import { balloonTextRangeRects } from '../../comics/balloonText.js';
import {
  contentOffsetToPlain,
  snippetReadingOf,
  resolveResourceRun,
  resourceBlockOnPage,
  svgBodyRectFor,
  xForPlainInResourceLine,
} from './resourceHit.js';

function appendRect(group: SVGGElement, x: number, y: number, width: number, height: number, fill: string, matrix: FrameAffine | null = null): SVGRectElement {
  const rect = document.createElementNS(SVG_NS, 'rect');
  rect.setAttribute('x', String(x));
  rect.setAttribute('y', String(y));
  rect.setAttribute('width', String(width));
  rect.setAttribute('height', String(height));
  rect.setAttribute('fill', fill);
  setMatrix(rect, matrix);
  group.appendChild(rect);
  return rect;
}

/** Put an overlay element through a composed frame's matrix (#910: a
 *  frame whose text is scaled or turned keeps its blocks in its own
 *  coordinates), or take the matrix off. Inside the group's flow frame,
 *  as the backends paint a frame inside the page's flow. */
function setMatrix(el: SVGElement, matrix: FrameAffine | null): void {
  if (matrix) el.setAttribute('transform', `matrix(${matrix.join(' ')})`);
  else el.removeAttribute('transform');
}

/**
 * Paint the selection of the focused resource editor (a table cell, caption,
 * note or SVG text node) onto its embed on this page: one rect per line for a
 * range, a thin caret when collapsed. Independent of the Markdown editor's
 * focus — the panel field owns the selection while it has focus.
 */
export function drawResourceSelection(
  group: SVGGElement,
  doc: VDTDocument,
  pageIndex: number,
  sel: ResourceSelection,
  debug: ResolvedDebugConfig,
): void {
  const collapsed = sel.from === sel.to;
  if (collapsed && !debug.cursorSync.enabled) return;
  if (!collapsed && !debug.selectionSync.enabled) return;
  const rangeFill = debug.selectionSync.color.hex;
  const caretFill = debug.cursorSync.color.hex;
  // The figure or table of a composed frame is drawn through its matrix.
  const owner = resourceBlockOnPage(doc, pageIndex, sel.resourceId);
  const matrix = owner ? blockFrameMatrix(doc.pages[pageIndex], owner.id) : null;
  const caret = (x: number, y: number, h: number) => appendRect(group, x - 1, y, 2, h, caretFill, matrix);

  if (sel.target.kind === 'svgText') {
    const body = svgBodyRectFor(doc, pageIndex, sel.resourceId);
    if (!body) return;
    const index = getSvgTextIndex(body.fileId);
    if (!index) return;
    const toPage = (b: SvgCharBox) => ({
      x: body.x + b.x0 * body.width,
      y: body.y + b.y0 * body.height,
      w: (b.x1 - b.x0) * body.width,
      h: (b.y1 - b.y0) * body.height,
    });
    if (collapsed) {
      const c = svgSourceOffsetToCaret(index, sel.head);
      if (c) {
        const r = toPage(c);
        caret(r.x, r.y, Math.max(1, r.h));
      }
      return;
    }
    for (const b of svgSourceRangeToBoxes(index, sel.from, sel.to)) {
      const r = toPage(b);
      appendRect(group, r.x, r.y, Math.max(1, r.w), Math.max(1, r.h), rangeFill, matrix);
    }
    return;
  }

  const block = owner;
  if (!block) return;
  const rb = block.resourceBlock!;
  const run = resolveResourceRun(rb, sel.target, snippetReadingOf(doc));
  if (!run) return;
  // The run's geometry is in the block's frame — the page for an upright
  // block, its upright frame for a rotated one, where a caret turns with it.
  const runCaret = (x: number, y: number, h: number) => {
    if (!rb.rotation) { caret(x, y, h); return; }
    const r = resourceBlockRectToPage(rb, { x: x - 1, y, width: 2, height: h });
    appendRect(group, r.x, r.y, r.width, r.height, caretFill, matrix);
  };
  const runRect = (x: number, y: number, w: number, h: number) => {
    const r = resourceBlockRectToPage(rb, { x, y, width: w, height: h });
    appendRect(group, r.x, r.y, Math.max(1, r.width), Math.max(1, r.height), rangeFill, matrix);
  };

  if (run.lines.length === 0) {
    // Empty run: an empty cell still has a rect to put the caret in.
    if (collapsed && sel.target.kind === 'cell') {
      const t = sel.target;
      const found = rb.table?.cells.find((c) => c.row === t.row && c.col === t.col);
      if (found) runCaret(found.rect.x + 3, found.rect.y + 2, Math.max(1, Math.min(found.rect.height - 4, 16)));
    }
    return;
  }

  const plainFrom = contentOffsetToPlain(run.sourceMap, sel.from);
  const plainTo = contentOffsetToPlain(run.sourceMap, sel.to);
  const plainHead = contentOffsetToPlain(run.sourceMap, sel.head);

  if (collapsed) {
    // Caret on the line containing the head (end of a line wins over the
    // start of the next when the head sits exactly on the boundary).
    for (let i = 0; i < run.lines.length; i++) {
      const st = run.stamped[i]!;
      const isLast = i === run.lines.length - 1;
      if (plainHead < st.plainStart || (plainHead > st.plainEnd && !isLast)) continue;
      if (plainHead > st.plainEnd && isLast) {
        const line = run.lines[i]!;
        runCaret(xForPlainInResourceLine(line, st, st.plainEnd), line.bbox.y, line.bbox.height);
        return;
      }
      const line = run.lines[i]!;
      runCaret(xForPlainInResourceLine(line, st, plainHead), line.bbox.y, line.bbox.height);
      return;
    }
    return;
  }

  for (let i = 0; i < run.lines.length; i++) {
    const st = run.stamped[i]!;
    const lo = Math.max(plainFrom, st.plainStart);
    const hi = Math.min(plainTo, st.plainEnd);
    if (hi <= lo) continue;
    const line = run.lines[i]!;
    const x1 = xForPlainInResourceLine(line, st, lo);
    const x2 = xForPlainInResourceLine(line, st, hi);
    runRect(x1, line.bbox.y, Math.max(1, x2 - x1), line.bbox.height);
  }
}

/**
 * Paint the baseline grid for a single page into the overlay SVG's
 * `g[data-role="baselines"]` group. Used by the HTML viewer (the canvas
 * viewer paints its grid directly onto the canvas). Mirrors canvas-backend's
 * `renderBaselineGrid`: horizontal lines at `y = contentY + baselineIncrement
 * * 0.8`, spaced by `baselineIncrement`, across the page width. On non-last
 * pages the grid is clipped to the content height actually consumed so no
 * phantom baselines trail below placed blocks.
 */
export function drawBaselines(
  svg: SVGSVGElement,
  doc: VDTDocument,
  pageIndex: number,
  /**
   * First-baseline offset within a line cell, in page-space px. Callers that
   * render text in the browser (HtmlPreview) should pass a runtime-measured
   * offset — the VDT's `0.8 * lineHeight` approximation matches the canvas
   * backend but not the browser's line-box metrics, so the grid would drift
   * a couple of pixels below the visible text baseline otherwise. When
   * omitted, the 0.8 fallback keeps the drawing compatible with canvas-mode
   * callers.
   */
  firstBaselineOffsetPx?: number,
): void {
  const group = svg.querySelector<SVGGElement>('g[data-role="baselines"]');
  if (!group) return;
  while (group.firstChild) group.removeChild(group.firstChild);

  const grid = doc.config.page.baselineGrid;
  if (!grid.enabled) return;

  const page = doc.pages[pageIndex];
  if (!page) return;

  const baselineIncrement = doc.baselineGrid;
  if (!(baselineIncrement > 0)) return;

  // HTML viewer forces margins to 0, so the content area spans the whole
  // page. Page has no margins in HTML mode; fall back to the whole page if
  // we ever generalize.
  const contentX = 0;
  const contentY = 0;
  const contentW = page.width;
  let contentH = page.height;

  const isLastPage = pageIndex === doc.pages.length - 1;
  if (!isLastPage && page.columns.length > 0) {
    // Columns may sit in several vertical bands (page-span blocks split the
    // page), so measure the used extent from the page top rather than from
    // each column's own top.
    const maxUsedBottom = Math.max(
      ...page.columns.map((col) => col.bbox.y + col.bbox.height - col.availableHeight),
    );
    contentH = maxUsedBottom - contentY;
  }

  const maxLines = Math.floor(contentH / baselineIncrement);
  const color = grid.color.hex;
  const lineWidth = 1; // px — thin screen hairline, matches canvas look.
  const firstOffset = firstBaselineOffsetPx ?? baselineIncrement * 0.8;

  for (let i = 0; i < maxLines; i++) {
    const y = contentY + firstOffset + i * baselineIncrement;
    const line = document.createElementNS(SVG_NS, 'line');
    line.setAttribute('x1', String(contentX));
    line.setAttribute('y1', String(y));
    line.setAttribute('x2', String(contentX + contentW));
    line.setAttribute('y2', String(y));
    line.setAttribute('stroke', color);
    line.setAttribute('stroke-width', String(lineWidth));
    line.setAttribute('shape-rendering', 'crispEdges');
    group.appendChild(line);
  }
}

/** Take every selection, caret and highlight mark off a page overlay. */
export function clearOverlay(svg: SVGSVGElement): void {
  const selectionGroup = svg.querySelector<SVGGElement>('g[data-role="selection"]');
  const cursorGroup = svg.querySelector<SVGGElement>('g[data-role="cursor"]');
  const looseLineGroup = svg.querySelector<SVGGElement>('g[data-role="looseLines"]');
  const cursorRect = cursorGroup?.firstElementChild as SVGRectElement | null;
  if (selectionGroup) while (selectionGroup.firstChild) selectionGroup.removeChild(selectionGroup.firstChild);
  if (looseLineGroup) while (looseLineGroup.firstChild) looseLineGroup.removeChild(looseLineGroup.firstChild);
  if (cursorRect) {
    cursorRect.style.display = 'none';
    cursorRect.style.visibility = 'hidden';
  }
  clearLightLayer(svg);
}

/** A 2D affine matrix `[a b c d e f]`, as SVG's `matrix()` takes it. */
export type Affine = [number, number, number, number, number, number];

/** The matrix of a parent transform `p` and a child transform `q` inside
 *  it, as SVG composes them (`q` applies first). */
export function multiplyAffine(p: Affine, q: Affine): Affine {
  return [
    p[0] * q[0] + p[2] * q[1],
    p[1] * q[0] + p[3] * q[1],
    p[0] * q[2] + p[2] * q[3],
    p[1] * q[2] + p[3] * q[3],
    p[0] * q[4] + p[2] * q[5] + p[4],
    p[1] * q[4] + p[3] * q[5] + p[5],
  ];
}

/** The matrix that undoes `m`. */
function invertAffine([a, b, c, d, e, f]: Affine): Affine {
  const det = a * d - b * c;
  return [d / det, -b / det, -c / det, a / det, (c * f - d * e) / det, (b * e - a * f) / det];
}

/** The editor's selection on text a story carried in from the chapter being
 *  edited (#943, #988): `chapter` is that chapter's position in the book,
 *  whose file the carried blocks' offsets are in. `only`: the page is not
 *  the chapter's own, so nothing but those words is marked. */
export interface CarriedSelection {
  chapter: number;
  only?: boolean;
}

export function drawOverlay(...args: Parameters<typeof drawOverlayMarks>): SVGRectElement | null {
  const rect = drawOverlayMarks(...args);
  // The marks on a dark ground are painted again, lightening (#1712).
  syncBackdropMarks(args[0]);
  return rect;
}

function drawOverlayMarks(
  svg: SVGSVGElement,
  doc: VDTDocument,
  pageIndex: number,
  selection: { from: number; to: number; head: number; spacesBefore?: number },
  debug: ResolvedDebugConfig,
  focused: boolean,
  caretBlockIdx: number,
  resourceSelection: ResourceSelection | null = null,
  carried?: CarriedSelection,
): SVGRectElement | null {
  const selectionGroup = svg.querySelector<SVGGElement>('g[data-role="selection"]');
  const cursorGroup = svg.querySelector<SVGGElement>('g[data-role="cursor"]');
  const looseLineGroup = svg.querySelector<SVGGElement>('g[data-role="looseLines"]');
  const cursorRect = cursorGroup?.firstElementChild as SVGRectElement | null;
  if (!selectionGroup || !cursorGroup || !cursorRect) return null;

  clearOverlay(svg);
  // A vertical page's marks are drawn in its flow frame, turned onto the
  // sheet the way the canvas paints the flow (`VDTPage.flow`): the caret
  // becomes a bar across the column, between two characters. A
  // right-to-left page's are mirrored with its flow.
  const flow = doc.pages[pageIndex]?.flow;
  const frameMatrix: Affine | null = !flow
    ? null
    : flow.writingMode === 'vertical-rl'
      ? [0, 1, -1, 0, flow.rotation.originX, flow.rotation.originY]
      : [-1, 0, 0, 1, flow.mirror.originX, 0];
  const frame = frameMatrix ? `matrix(${frameMatrix.join(' ')})` : null;
  const mirrored = flow?.writingMode === 'horizontal-tb';
  for (const g of [selectionGroup, cursorGroup, looseLineGroup]) {
    if (!g) continue;
    if (frame) g.setAttribute('transform', frame);
    else g.removeAttribute('transform');
  }

  // The caret is set through the frame of the block it stands in (#910).
  setMatrix(cursorRect, null);
  const page = doc.pages[pageIndex];
  const matrixOf = (blockId: string | undefined): FrameAffine | null =>
    blockId === undefined ? null : blockFrameMatrix(page, blockId);

  // A resource editor's selection paints regardless of Markdown editor focus.
  if (resourceSelection && !carried?.only) drawResourceSelection(selectionGroup, doc, pageIndex, resourceSelection, debug);

  // Loose-line highlight: paint lines whose justified space ratio exceeds the
  // threshold (the engine's `findLooseLines`, as `drawLooseLines` paints them).
  if (looseLineGroup && debug.looseLineHighlight.enabled && !carried?.only) {
    const fill = debug.looseLineHighlight.color.hex;
    for (const loose of findLooseLines(doc, { threshold: debug.looseLineHighlight.threshold, pageIndex })) {
      appendRect(looseLineGroup, loose.x, loose.y, loose.width, loose.height, fill, matrixOf(loose.block.id));
    }
  }

  // The characters the text's face lacks: always marked.
  if (looseLineGroup && !carried?.only) {
    for (const m of glyphMarks(doc, pageIndex, mirrored)) appendRect(looseLineGroup, m.x, m.y, m.width, m.height, m.fill, matrixOf(m.block.id));
  }

  // Stacks (#1463), while the rule warns or avoids them.
  if (looseLineGroup && !carried?.only) {
    for (const m of stackMarks(doc, pageIndex, mirrored)) appendRect(looseLineGroup, m.x, m.y, m.width, m.height, m.fill, matrixOf(m.block.id));
  }

  const { from, to, head } = selection;
  const isCollapsed = from === to;
  const cursorActive = debug.cursorSync.enabled && isCollapsed;
  const selectionActive = debug.selectionSync.enabled && !isCollapsed;

  if (!focused) return null;
  if (!cursorActive && !selectionActive) return null;

  // The scroll-target rect is positioned at the selection's `head` (the
  // active end). When the selection is collapsed this coincides with the
  // visible caret; when it isn't, the rect is still positioned but kept
  // invisible so callers can scroll it into view without drawing anything.
  const bandTitles = carried?.only ? [] : bandTitleBlocks(doc, pageIndex);
  // A band title's characters are measured here, in the language the
  // layout measured them in and the page paints them in (#770).
  const bandLang = documentShapingLanguage(doc);
  const hiddenUnderBand = (b: VDTBlock): boolean => isHiddenUnderBand(b, bandTitles);
  const caretBlock = doc.blocks[caretBlockIdx];
  let cursorPositioned = false;

  // The texts of the band a caret and a selection are drawn on: the title,
  // not the number or the label the design writes over its range (#1810).
  const drawnTitles = carried?.only ? [] : bandCaretTitles(doc).filter((t) => t.pageIndex === pageIndex);
  const bandCaretBlock = (drawnTitles.find((t) => head >= t.title.sourceStart! && head <= t.title.sourceEnd!)
    ?? drawnTitles.find((t) => head >= t.start && head <= t.end))?.title;
  if (bandCaretBlock) {
    const boxes = bandLineBoxes(bandCaretBlock, bandLang);
    const plainCaret = bandSourceToPlain(bandCaretBlock, head);
    const box = boxes.find((b) => plainCaret >= b.plainStart && plainCaret <= bandLineEnd(b))
      ?? boxes[boxes.length - 1];
    if (box) {
      let x = bandPrefixX(box, plainCaret - box.plainStart);
      // Past the spaces typed at the title's end, which the layout drops
      // (#1717); the editing layout keeps them, hung after the line (#1858).
      const titleSpaces = box.hang ? 0 : selection.spacesBefore ?? 0;
      if (titleSpaces > 0 && box === boxes[boxes.length - 1] && plainCaret >= box.plainStart + box.text.length && head >= bandCaretBlock.sourceEnd!) x += titleSpaces * spaceWidth(box.font, box.height * 0.2);
      cursorRect.setAttribute('x', String(x - 1.5));
      cursorRect.setAttribute('y', String(box.y));
      cursorRect.setAttribute('width', '3');
      cursorRect.setAttribute('height', String(box.height));
      cursorRect.setAttribute('fill', debug.cursorSync.color.hex);
      setMatrix(cursorRect, matrixOf(bandTitleOwner(bandCaretBlock)));
      cursorRect.style.display = '';
      cursorRect.style.visibility = cursorActive ? '' : 'hidden';
      cursorPositioned = true;
    }
  }

  if (!cursorPositioned && caretBlock && caretBlock.pageIndex === pageIndex && !hiddenUnderBand(caretBlock)) {
    const prefixLen = caretBlock.plainPrefixLen ?? 0;
    const plainLen = prefixLen + (caretBlock.sourceMap?.length ?? 0);
    let plainCaret: number;
    if (caretBlock.sourceStart !== undefined && head < caretBlock.sourceStart) {
      plainCaret = prefixLen;
    } else {
      const mapped = sourceToPlainIndex(caretBlock, head);
      plainCaret = mapped === null ? prefixLen : Math.min(mapped, plainLen);
    }
    for (const line of caretBlock.lines) {
      const lineStart = line.plainStart;
      const lineEnd = line.plainEnd;
      if (lineStart === undefined || lineEnd === undefined) continue;
      if (plainCaret < lineStart || plainCaret > lineEnd) continue;
      // In a superscript or a subscript the caret takes the script's box
      // (#1816), else the line's.
      const place = caretPlaceInLine(caretBlock, line, plainCaret - lineStart, mirrored, bandLang, head);
      let x = place.x;
      // Past the spaces typed at the block's end, which the layout drops (#1714).
      const spaces = selection.spacesBefore ?? 0;
      if (spaces > 0 && plainCaret >= plainLen && caretBlock.sourceEnd !== undefined && head >= caretBlock.sourceEnd) x += spaces * lineEndSpaceAdvance(caretBlock, line, mirrored);
      cursorRect.setAttribute('x', String(x - 1.5));
      cursorRect.setAttribute('y', String(place.top));
      cursorRect.setAttribute('width', '3');
      cursorRect.setAttribute('height', String(place.bottom - place.top));
      cursorRect.setAttribute('fill', debug.cursorSync.color.hex);
      setMatrix(cursorRect, matrixOf(caretBlock.id));
      if (cursorActive) {
        cursorRect.style.display = '';
        cursorRect.style.visibility = '';
      } else {
        // Keep the rect in layout so callers can read getBoundingClientRect()
        // for scroll-to-selection, but don't paint it.
        cursorRect.style.display = '';
        cursorRect.style.visibility = 'hidden';
      }
      cursorPositioned = true;
      break;
    }
    if (!selectionActive) return cursorPositioned ? cursorRect : null;
  }

  if (!selectionActive) return cursorPositioned ? cursorRect : null;

  for (const { title } of drawnTitles) {
    const tStart = title.sourceStart!;
    const tEnd = title.sourceEnd!;
    if (tEnd <= from || tStart > to) continue;
    const plainFrom = bandSourceToPlain(title, from);
    const plainTo = bandSourceToPlain(title, to);
    const titleMatrix = matrixOf(bandTitleOwner(title));
    for (const box of bandLineBoxes(title, bandLang)) {
      const lineStart = box.plainStart;
      const lineEnd = bandLineEnd(box);
      const lo = Math.max(plainFrom, lineStart);
      const hi = Math.min(plainTo, lineEnd);
      if (hi > lo) {
        const x1 = bandPrefixX(box, lo - lineStart);
        const x2 = bandPrefixX(box, hi - lineStart);
        const rect = document.createElementNS(SVG_NS, 'rect');
        rect.setAttribute('x', String(x1));
        rect.setAttribute('y', String(box.y));
        rect.setAttribute('width', String(Math.max(1, x2 - x1)));
        rect.setAttribute('height', String(box.height));
        rect.setAttribute('fill', debug.selectionSync.color.hex);
        setMatrix(rect, titleMatrix);
        selectionGroup.appendChild(rect);
      }
    }
  }

  // The words lettered in a comic's balloons (#796): their rects lie in
  // each balloon's own frame, put on the sheet by its turn and lean; the
  // comics are laid out on the sheet, so the group's flow frame (a
  // vertical or mirrored page) is undone first.
  if (page && !carried?.only) {
    const unframe = frameMatrix ? invertAffine(frameMatrix) : null;
    for (const comic of pageComics(page)) {
      for (const balloon of comic.balloons) {
        const rects = balloonTextRangeRects(balloon, from, to, { lang: bandLang });
        if (rects.length === 0) continue;
        const turn = comicBalloonMatrix(balloon) ?? null;
        const m = unframe && turn ? multiplyAffine(unframe, turn) : unframe ?? turn;
        for (const r of rects) {
          const rect = document.createElementNS(SVG_NS, 'rect');
          rect.setAttribute('x', String(r.x));
          rect.setAttribute('y', String(r.y));
          rect.setAttribute('width', String(Math.max(1, r.width)));
          rect.setAttribute('height', String(r.height));
          rect.setAttribute('fill', debug.selectionSync.color.hex);
          if (m) rect.setAttribute('transform', `matrix(${m.join(' ')})`);
          selectionGroup.appendChild(rect);
        }
      }
    }
  }

  const blocks = doc.blocks.filter((b) => b.pageIndex === pageIndex && !hiddenUnderBand(b));
  for (const block of blocks) {
    if (block.sourceStart === undefined || block.sourceEnd === undefined) continue;
    // Text a story carried in from another chapter (#943) is in that
    // chapter's file: only a selection of that chapter is in it (#988).
    if (block.sourceChapter !== carried?.chapter && (block.sourceChapter !== undefined || carried?.only)) continue;
    if (block.sourceEnd <= from) continue;
    if (block.sourceStart > to) continue;

    const prefixLen = block.plainPrefixLen ?? 0;
    const plainEnd = prefixLen + (block.sourceMap?.length ?? 0);
    const plainFrom = from <= block.sourceStart ? prefixLen : (sourceToPlainIndex(block, from) ?? prefixLen);
    const plainTo = to >= block.sourceEnd ? plainEnd : (sourceToPlainIndex(block, to) ?? plainEnd);
    const blockMatrix = matrixOf(block.id);

    for (const line of block.lines) {
      const lineStart = line.plainStart;
      const lineEnd = line.plainEnd;
      if (lineStart === undefined || lineEnd === undefined) continue;

      {
        const lo = Math.max(plainFrom, lineStart);
        const hi = Math.min(plainTo, lineEnd);
        if (hi <= lo) continue;
        // A bidi line shows the range as the pieces it is painted in.
        for (const { x1, x2 } of plainRangeInLine(block, line, lo - lineStart, hi - lineStart, mirrored, bandLang)) {
          const rect = document.createElementNS(SVG_NS, 'rect');
          rect.setAttribute('x', String(x1));
          rect.setAttribute('y', String(line.bbox.y));
          rect.setAttribute('width', String(Math.max(1, x2 - x1)));
          rect.setAttribute('height', String(line.bbox.height));
          rect.setAttribute('fill', debug.selectionSync.color.hex);
          setMatrix(rect, blockMatrix);
          selectionGroup.appendChild(rect);
        }
      }
    }
  }
  return cursorPositioned ? cursorRect : null;
}
