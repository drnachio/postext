// Painting a whole block: list markers, task boxes, drop caps, strikes,
// strip captions, and the upright/vertical entry point.
import type { BoundingBox, VDTBlock, VDTDropCap, VDTLine } from '../../vdt.js';
import { renderHeaderFooterSlot } from '../headerFooter.js';
import { renderResourceBlock } from '../renderResourceBlock.js';
import { lineTrailingTracking } from '../../paint/lineInk.js';
import { verticalPaintActive, fillFlowText } from '../verticalText.js';
import { mirroredPaintActive } from '../mirrorFrame.js';
import { paintRunInDirection } from '../runDirection.js';
import { markerSetText } from '../../writing/bidi.js';
import { paintLineHighlights, paintLineMarks } from '../annotations.js';
import { paintLinkUnderlines } from './linkPaint.js';
import { taskBoxTick } from '../../paint/taskBox.js';
import { fontSizePxOf } from '../../measure/breakRules.js';
import { saveContext, restoreContext, setLetterSpacing } from '../contextState.js';
import { renderLine } from './lines.js';
import { paintChip } from '../chip.js';
import { paintLineQr } from '../lineQr.js';
import type { BlockTextStyle } from './segments.js';

/**
 * The box of a task item (`VDTBlock.bulletBox`, #765): a square outline
 * from `bulletOffsetX`, centred on `bulletY`, its stroke inside the
 * square, and a tick with round ends when the item is done. Paths only:
 * no font draws it. In the flow of a vertical or a right-to-left page the
 * tick's points are turned or mirrored back, so it reads as on any page.
 */
function renderTaskBox(ctx: CanvasRenderingContext2D, block: VDTBlock): void {
  const box = block.bulletBox;
  const firstLine = block.lines[0];
  if (!box || block.bulletOffsetX === undefined || !firstLine) return;
  const { side, stroke } = box;
  const cx = block.bulletOffsetX + side / 2;
  const cy = block.bulletY ?? firstLine.baseline;
  saveContext(ctx);
  ctx.strokeStyle = block.bulletColor ?? block.color;
  ctx.lineWidth = stroke;
  ctx.lineJoin = 'miter';
  ctx.beginPath();
  ctx.rect(cx - (side - stroke) / 2, cy - (side - stroke) / 2, side - stroke, side - stroke);
  ctx.stroke();
  if (box.checked) {
    const tick = taskBoxTick(side, verticalPaintActive() ? 'vertical' : mirroredPaintActive() ? 'mirrored' : undefined);
    ctx.lineJoin = 'round';
    ctx.lineCap = 'round';
    ctx.beginPath();
    tick.forEach(([dx, dy], i) => (i === 0 ? ctx.moveTo(cx + dx, cy + dy) : ctx.lineTo(cx + dx, cy + dy)));
    ctx.stroke();
  }
  restoreContext(ctx);
}

function renderBullet(ctx: CanvasRenderingContext2D, block: VDTBlock): void {
  if (block.bulletBox) {
    renderTaskBox(ctx, block);
    return;
  }
  // A code callout's glyph (#2010) on the item's first baseline.
  if (block.bulletChip && block.bulletOffsetX !== undefined) {
    const chip = block.bulletChip;
    const first = block.lines[0];
    if (first) paintChip(ctx, chip, block.bulletOffsetX, block.bulletBaselineY ?? first.baseline, () => chip.color ?? block.color);
    return;
  }
  if (!block.bulletText || !block.bulletFontString || block.bulletOffsetX === undefined) return;
  const firstLine = block.lines[0];
  if (!firstLine) return;
  saveContext(ctx);
  ctx.fillStyle = block.bulletColor ?? block.color;
  // A marker set as text (a contents number) sits on `bulletBaselineY` as
  // its baseline. A list bullet is centred on `bulletY` the way the PDF sets
  // it (postext-pdf `markers.ts`): its alphabetic baseline 0.3 em of its own
  // size below `bulletY`. `textBaseline = 'middle'` would centre the em box
  // by the face's ascent and descent instead, which puts a bullet from a face
  // with tall metrics (a symbol font) higher on screen than in the PDF.
  const onBaseline = block.bulletBaselineY !== undefined;
  ctx.textBaseline = 'alphabetic';
  const midY = block.bulletY ?? firstLine.baseline;
  const baselineOf = (fontString: string): number =>
    onBaseline ? block.bulletBaselineY! : midY + fontSizePxOf(fontString) * 0.3;
  // A marker of a right-to-left item reads in its direction (#664).
  const put = (text: string, x: number, y: number): void => {
    if (block.bulletDirection) fillMarkerRuns(ctx, text, x, y, block.bulletDirection);
    else fillFlowText(ctx, text, x, y);
  };
  ctx.font = block.bulletFontString;
  put(block.bulletText, block.bulletOffsetX, baselineOf(block.bulletFontString));
  // Ordered-list separator styled apart from the number (own font/colour).
  if (block.separatorText && block.separatorX !== undefined) {
    ctx.fillStyle = block.separatorColor ?? block.bulletColor ?? block.color;
    const separatorFont = block.separatorFontString ?? block.bulletFontString;
    ctx.font = separatorFont;
    const separatorY = baselineOf(separatorFont);
    put(block.separatorText, block.separatorX, separatorY);
    // The prefix run before the number, in the separator's style.
    if (block.prefixText && block.prefixX !== undefined) put(block.prefixText, block.prefixX, separatorY);
  }
  restoreContext(ctx);
}

/**
 * A marker that reads right to left (`VDTBlock.bulletDirection`, #664) at
 * `x`, its left edge in the flow: one text set right to left
 * (`markerSetText`), which the browser orders and mirrors as it does the
 * HTML's box of the same text; a mirrored flow turns it back once, about
 * its box.
 *
 * Up to postext 1.29 it was painted run by run (`markerRuns`), each run a
 * text of its own, and a run with no letter set alone takes the face's
 * Latin forms where in the marker it takes the ones of the text around
 * it: in Amiri bold at 27.08 px `(١)` is 40.65 px wide as one text, in
 * the layout and in the HTML, and 31.22 px as its three runs; `١.` 24.43
 * against 22.02. A marker whose runs are as wide alone (`1-`, `•`,
 * `الفصل 3`) is painted on the same pixels either way (#770).
 */
function fillMarkerRuns(ctx: CanvasRenderingContext2D, text: string, x: number, y: number, direction: 'rtl' | 'rtl-arabic'): void {
  paintRunInDirection(ctx, true, () => fillFlowText(ctx, markerSetText(text, direction), x, y), text);
}

/** A paragraph's drop cap (#623) on its baseline, and an opening mark
 *  hung before it at text size. */
function renderDropCap(ctx: CanvasRenderingContext2D, cap: VDTDropCap): void {
  saveContext(ctx);
  ctx.textBaseline = 'alphabetic';
  ctx.fillStyle = cap.color;
  ctx.font = cap.fontString;
  fillFlowText(ctx, cap.text, cap.x, cap.baselineY);
  if (cap.hang) {
    ctx.font = cap.hang.fontString;
    fillFlowText(ctx, cap.hang.text, cap.hang.x, cap.hang.baselineY);
  }
  restoreContext(ctx);
}

function renderStrikethrough(ctx: CanvasRenderingContext2D, block: VDTBlock): void {
  if (!block.strikethroughText) return;
  saveContext(ctx);
  ctx.strokeStyle = block.color;
  ctx.lineWidth = Math.max(1, block.lines[0]?.bbox.height ? block.lines[0].bbox.height * 0.05 : 1);
  for (const line of block.lines) {
    // Mid-height of the line box, close to x-height center.
    const y = line.baseline - (line.bbox.height * 0.28);
    ctx.beginPath();
    ctx.moveTo(line.bbox.x, y);
    ctx.lineTo(line.bbox.x + line.bbox.width, y);
    ctx.stroke();
  }
  restoreContext(ctx);
}

/** A strip's caption (`VDTBlock.stripCaption`, #590): the bar behind it,
 *  then its lines in the caption's fonts and colours. */
function renderStripCaption(ctx: CanvasRenderingContext2D, block: VDTBlock): void {
  const caption = block.stripCaption;
  if (!caption) return;
  if (caption.bar) {
    const { rect, background } = caption.bar;
    saveContext(ctx);
    ctx.fillStyle = background;
    ctx.fillRect(block.bbox.x + rect.x, block.bbox.y + rect.y, rect.width, rect.height);
    restoreContext(ctx);
  }
  const style: BlockTextStyle = {
    font: block.fontString,
    boldFont: block.boldFontString,
    italicFont: block.italicFontString,
    boldItalicFont: block.boldItalicFontString,
    color: block.color,
    boldColor: undefined,
    italicColor: undefined,
    refColor: block.refColor,
    ...(block.wordSpacing ? { wordSpacing: block.wordSpacing } : {}),
  };
  for (const line of block.lines.slice(caption.firstLine, caption.firstLine + caption.lineCount)) {
    if (line.highlights) paintLineHighlights(ctx, line);
    renderLine(ctx, line, style, block.textAlign, block.bbox.width, block.bbox.x, lineTrailingTracking(line, line.letterSpacing ?? 0), line.letterSpacing ?? 0, false);
    if (line.marks) paintLineMarks(ctx, line, block.color);
    if (line.linkUnderlines) paintLinkUnderlines(ctx, line, block.color);
  }
}

export function renderBlock(
  ctx: CanvasRenderingContext2D,
  block: VDTBlock,
  columnWidth: number,
  columnX: number,
  /** The document's single ink (`documentInkHex`), null when off. */
  inkHex: string | null = null,
  /** The areas being painted (flow coordinates, #1848), when the page is
   *  painted by area: a line of running text too far from all of them to
   *  paint in any is left out. */
  bands?: readonly BoundingBox[],
): void {
  if (block.hidden) return;
  // A box printed upside down (#1229): painted turned about its centre.
  if (block.turn) {
    const { cx, cy } = block.turn;
    saveContext(ctx);
    ctx.translate(cx, cy);
    ctx.rotate(Math.PI);
    ctx.translate(-cx, -cy);
    try {
      renderBlockUpright(ctx, block, columnWidth, columnX, inkHex);
    } finally {
      restoreContext(ctx);
    }
    return;
  }
  renderBlockUpright(ctx, block, columnWidth, columnX, inkHex, bands && cullsLines(block) ? bands : undefined);
}

/** Whether the lines of `block` may be left out one by one: running text
 *  that paints nothing across its lines. */
function cullsLines(block: VDTBlock): boolean {
  return (block.type === 'paragraph' || block.type === 'listItem' || block.type === 'blockquote') && !block.designOverlay && !block.dropCap
    && !block.callout && !block.comic && !block.turn && !block.strikethroughText;
}

/** Whether `line` paints nothing in any of `bands`: its box and a line's
 *  room above and below it (with the marks that reach past it) meet none. */
function lineOutside(line: VDTLine, bands: readonly BoundingBox[]): boolean {
  if (line.qr) return false;
  const room = line.bbox.height + Math.max(line.markInk?.above ?? 0, line.markInk?.below ?? 0);
  if (room <= 0) return false;
  const top = line.bbox.y - room;
  const bottom = line.bbox.y + line.bbox.height + room;
  return bands.every((b) => top > b.y + b.height || bottom < b.y);
}

function renderBlockUpright(
  ctx: CanvasRenderingContext2D,
  block: VDTBlock,
  columnWidth: number,
  columnX: number,
  inkHex: string | null,
  bands?: readonly BoundingBox[],
): void {
  if (block.designOverlay) {
    renderHeaderFooterSlot(ctx, block.designOverlay, inkHex);
    return;
  }
  if (block.type === 'resource' && !block.comic) {
    renderResourceBlock(ctx, block, inkHex);
    return;
  }
  if (block.comic) {
    // A strip (painted on the sheet with the page's comics): only its
    // caption is the block's, its bar first.
    renderStripCaption(ctx, block);
    return;
  }
  if (block.type === 'listItem') {
    renderBullet(ctx, block);
  }
  if (block.dropCap) renderDropCap(ctx, block.dropCap);
  const style: BlockTextStyle = {
    font: block.fontString,
    boldFont: block.boldFontString,
    italicFont: block.italicFontString,
    boldItalicFont: block.boldItalicFontString,
    color: block.color,
    boldColor: block.boldColor,
    italicColor: block.italicColor,
    refColor: block.refColor,
    ...(block.wordSpacing ? { wordSpacing: block.wordSpacing } : {}),
  };
  // Justify against the block's own measure, not the column: a block inside a
  // callout (or any narrower container) was laid out for its inner width,
  // and the HTML backend already does the same. Flow blocks fill their
  // column, so this is identical for them.
  void columnWidth;
  void columnX;
  // Tracking: the block (column balancing, a runt set short — negative)
  // and each line (justification tracking) were measured with this much
  // extra advance after every glyph, so paint them the same way.
  const tocEntry = block.tocEntry !== undefined;
  for (const line of block.lines) {
    if (bands && lineOutside(line, bands)) continue;
    const tracking = (block.letterSpacing ?? 0) + (line.letterSpacing ?? 0);
    // Highlight bands (`:mark[…]`, #888), under the text.
    if (line.highlights) paintLineHighlights(ctx, line);
    if (tracking !== 0) setLetterSpacing(ctx, tracking);
    renderLine(ctx, line, style, block.textAlign, block.bbox.width, block.bbox.x, lineTrailingTracking(line, tracking), tracking, tocEntry);
    if (tracking !== 0) setLetterSpacing(ctx, 0);
    // Emphasis dots, proper-name and book-title lines (#193).
    if (line.marks) paintLineMarks(ctx, line, block.color);
    if (line.linkUnderlines) paintLinkUnderlines(ctx, line, block.color);
    // A link note's QR code (#1302).
    if (line.qr) paintLineQr(ctx, line as typeof line & { qr: NonNullable<typeof line.qr> }, block.color);
  }
  if (block.strikethroughText) {
    renderStrikethrough(ctx, block);
  }
}
