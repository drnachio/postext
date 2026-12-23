// Figures in the semantic .docx (#1390): an inline picture (SVG as
// `asvg:svgBlip` over a PNG fallback) or a Word table, and a Word caption
// (label, SEQ number, then the caption text mapped to the figure's own
// words in the Markdown or to the resource's field).

import { strFromU8, strToU8 } from '../../../util/compress.js';
import type { ContentBlock, InlineSpan } from '../../../parse/types.js';
import type { Resource } from '../../../types.js';
import type { ResolvedConfig } from '../../../vdt.js';
import { resolveResourcePlacement } from '../../../pipeline/floats/floatPlacement.js';
import { floatWidthIn } from '../../../pipeline/floats/placementLength.js';
import { thinParagraph } from '../design/bands.js';
import { sniffPicture, svgWithWordFonts } from '../../formatted/pictures.js';
import { svgTextAsPaths } from '../../svg/text.js';
import { escapeAttr } from '../../xml.js';
import { blockId, type PreparedPicture, type WriterContext } from '../context.js';
import { resourceRefLabel } from '../engineNumbers.js';
import { FragmentBuilder } from '../fragments.js';
import { rawSdt } from '../raw.js';
import { STYLE } from '../styles.js';
import { renderTable } from '../tables.js';
import { blockSdt, emu, paragraph, px, rPr, textRuns, twips } from '../wml.js';
import { captionLabel, captionParagraph, captionPlace, figureLabels, ownWord } from './captions.js';
import { videoLink, videoPosterSvg } from './video.js';

export { captionPlace };

type RefSpan = NonNullable<InlineSpan['ref']>;

const SVG_EXT = '{96DAC541-7B7A-43D3-8B79-37D633B846F1}';
const BITMAP_EXT: Record<string, 'png' | 'jpeg' | 'gif'> = { png: 'png', jpeg: 'jpeg', jpg: 'jpeg', gif: 'gif', 'image/png': 'png', 'image/jpeg': 'jpeg', 'image/gif': 'gif' };

/** Choose the OPC part type from the picture bytes. A stale type in
 *  the resource catalog must not produce an unreadable media part. */
function bitmapExtension(ctx: WriterContext, id: string, format: string, bytes: Uint8Array) {
  const actual = sniffPicture(bytes);
  if (!actual || actual === 'svg') {
    ctx.warn('pictureFormat', `Picture "${id}" is not a PNG, JPEG or GIF bitmap: left out.`);
    return undefined;
  }
  if (actual !== BITMAP_EXT[format.toLowerCase()]) {
    ctx.warn('pictureFormat', `Picture "${id}" is declared as ${format}, but its bytes are ${actual}: using ${actual}.`);
  }
  return actual;
}

/** The width a resource's picture may take, px, and where it stands: its
 *  slot (the column, or the whole text area when it spans the page) times
 *  its placement's width (`placement.width`, else its type's default: an
 *  ornament a fifth of the column wide), as the engine sizes it (#1444). A
 *  width given as a length (#1461) is that many px of the slot at most;
 *  `fraction` is then its share of the slot. A full-page plate (`plate`)
 *  takes the whole text area. */
export function pictureSlot(ctx: WriterContext, res: Resource): { px: number; align: 'left' | 'center' | 'right'; fraction: number; side: boolean; plate: boolean } {
  const place = resolveResourcePlacement(res, ctx.resourceTypes.find((t) => t.id === res.typeId));
  const r = ctx.plain?.book ?? ctx.resolved;
  const side = place.span === 'side' && r.layout.layoutType === 'oneAndHalf';
  const slot = place.span === 'page' ? (ctx.plain ?? ctx).textAreaPx : side ? sideColumnPx(ctx, r) : (ctx.plain ?? ctx).columnPx;
  const width = Math.max(1, place.rotate ? slot : floatWidthIn(place, slot, ctx.units.dpi));
  // The plain design centres every picture, as wide as the book prints it
  // and no wider than the text: a width of its own, as a side figure's is,
  // not a share of where it stands; a plate is a picture like the others.
  if (ctx.plain) return { px: Math.max(1, Math.min(ctx.columnPx, width)), align: 'center', fraction: 1, side: true, plate: false };
  return { px: width, align: place.align, fraction: Math.min(1, width / slot), side, plate: place.plate };
}

/** The box a full-page plate (#1461) fills in the semantic .docx: the text
 *  area's width, and its height less room for a caption and note (four
 *  body lines), as the engine sets a plate in the content area. */
function plateBox(ctx: WriterContext): { w: number; h: number } {
  const r = ctx.resolved;
  const height = px(ctx.units, r.page.height) - px(ctx.units, r.page.margins.top) - px(ctx.units, r.page.margins.bottom);
  const line = (gapTwips(ctx) * ctx.units.dpi) / 1440;
  return { w: ctx.textAreaPx, h: Math.max(1, height - 4 * line) };
}

/** A picture `w` × `h` (any unit) enlarged or reduced to fill `box`, its
 *  proportions kept. */
function fillBox(w: number, h: number, box: { w: number; h: number }): { w: number; h: number } {
  const k = w > 0 && h > 0 ? Math.min(box.w / w, box.h / h) : 1;
  return { w: Math.max(1, w * k), h: Math.max(1, h * k) };
}

/** The width of a column-and-a-half layout's side column, px: a picture
 *  set there (`span: 'side'`, a margin diagram) is that wide in print. */
function sideColumnPx(ctx: WriterContext, r: ResolvedConfig): number {
  const text = px(ctx.units, r.page.width) - px(ctx.units, r.page.margins.left) - px(ctx.units, r.page.margins.right);
  // As the page geometry splits the text area (`pageGeometry`).
  return Math.max(1, ((text - px(ctx.units, r.layout.gutterWidth)) * Math.min(99, Math.max(1, r.layout.sideColumnPercent))) / 100);
}

/** The most a picture is prepared at: as wide as the widest place it can
 *  stand (a figure in a box or band set across the page takes the whole
 *  text area); where it stands fits it down (`pictureRun`). */
function preparedPx(ctx: WriterContext, res: Resource): number {
  const slot = pictureSlot(ctx, res);
  return slot.side ? slot.px : Math.max(1, ctx.textAreaPx * slot.fraction);
}

/** Display size of a picture in px at the book's dpi: its pixels at its
 *  own resolution, fitted to `maxPx` (a smaller picture keeps its size). */
function displaySize(ctx: WriterContext, w: number, h: number, maxPx: number, resolution?: number): { w: number; h: number } {
  const scale = resolution && resolution > 0 ? ctx.units.dpi / resolution : 1;
  let dw = w * scale;
  let dh = h * scale;
  if (dw > maxPx) {
    dh *= maxPx / dw;
    dw = maxPx;
  }
  return { w: Math.max(1, dw), h: Math.max(1, dh) };
}

/** Size of a vector picture or a video poster: the slot's width, as the
 *  engine sets them, and the picture's ratio. */
function columnSize(widthPx: number, w: number, h: number): { w: number; h: number } {
  const ratio = w > 0 && h > 0 ? h / w : 0.75;
  return { w: widthPx, h: Math.max(1, widthPx * ratio) };
}

/** Embed the pictures of the resources shown (bitmaps as they are, SVGs
 *  rasterized for the fallback). Async because rasterizing is. */
export async function prepareMedia(ctx: WriterContext, ids: Iterable<string>): Promise<void> {
  for (const id of ids) {
    if (ctx.media.has(id)) continue;
    const res = ctx.resources.get(id);
    if (!res) continue;
    const slot = preparedPx(ctx, res);
    // A full-page plate (#1461) fills the text area, enlarged if need be.
    const plate = pictureSlot(ctx, res).plate ? plateBox(ctx) : undefined;
    if (res.kind === 'bitmap' && res.bitmap) {
      const bytes = ctx.resourceBytes?.(res.bitmap.fileId);
      if (!bytes) {
        ctx.warn('pictureMissing', `Picture "${id}" has no file: left out.`);
        continue;
      }
      const ext = bitmapExtension(ctx, id, res.bitmap.format, bytes);
      if (!ext) continue;
      const size = plate ? fillBox(res.bitmap.width, res.bitmap.height, plate) : displaySize(ctx, res.bitmap.width, res.bitmap.height, slot, res.bitmap.resolution);
      ctx.media.set(id, { rel: ctx.pkg.addMedia(bytes, ext), widthPx: size.w, heightPx: size.h });
    } else if (res.kind === 'video' && res.video?.poster) {
      // A video prints as its poster frame.
      const poster = res.video.poster;
      const bytes = ctx.resourceBytes?.(poster.fileId);
      if (!bytes) continue;
      const ext = bitmapExtension(ctx, id, poster.format, bytes);
      if (!ext) continue;
      const size = plate ? fillBox(poster.width, poster.height, plate) : columnSize(slot, poster.width, poster.height);
      ctx.media.set(id, { rel: ctx.pkg.addMedia(bytes, ext), widthPx: size.w, heightPx: size.h });
    } else if (res.kind === 'video') {
      // A video with no poster: the dark frame, play mark and QR code the
      // print sets in its place. The plain design draws none: the video's
      // name and address stand there as text.
      if (ctx.plain) continue;
      const size = plate ? fillBox(res.video?.width ?? 16, res.video?.height ?? 9, plate) : columnSize(slot, res.video?.width ?? 16, res.video?.height ?? 9);
      const svg = videoPosterSvg(res, ctx.resolved, size.w, size.h);
      const scale = 300 / ctx.units.dpi;
      const png = ctx.rasterizeSvg ? await ctx.rasterizeSvg(svg, Math.round(size.w * scale), Math.round(size.h * scale)) : undefined;
      if (!png) continue;
      ctx.media.set(id, { rel: ctx.pkg.addMedia(png, 'png'), svgRel: ctx.pkg.addMedia(strToU8(svg), 'svg'), widthPx: size.w, heightPx: size.h });
    } else if (res.kind === 'svg' && res.svg) {
      const bytes = ctx.resourceBytes?.(res.svg.fileId);
      if (!bytes) {
        ctx.warn('pictureMissing', `Picture "${id}" has no file: left out.`);
        continue;
      }
      const w = res.svg.width ?? 800;
      const h = res.svg.height ?? (res.svg.width ? res.svg.width * 0.75 : 600);
      const size = plate ? fillBox(w, h, plate) : columnSize(slot, w, h);
      const scale = 300 / ctx.units.dpi;
      const png = ctx.rasterizeSvg ? await ctx.rasterizeSvg(strFromU8(bytes), Math.round(size.w * scale), Math.round(size.h * scale)) : undefined;
      if (!png) {
        ctx.warn('svgWithoutFallback', `SVG "${id}" needs a bitmap fallback (rasterizeSvg) to be shown in Word: left out.`);
        continue;
      }
      ctx.media.set(id, { rel: ctx.pkg.addMedia(png, 'png'), svgRel: ctx.pkg.addMedia(strToU8(svgWithWordFonts(svgTextAsPaths(strFromU8(bytes), ctx.plan), ctx.plan)), 'svg'), widthPx: size.w, heightPx: size.h });
    }
  }
}

/** The picture as an inline drawing, scaled down to `maxPx` (the width
 *  available where it stands: a box cell is narrower than the column). */
export function pictureRun(ctx: WriterContext, pic: PreparedPicture, name: string, alt: string, maxPx: number, link?: string): string {
  const id = ctx.pkg.nextDrawingId();
  const scale = maxPx > 0 && pic.widthPx > maxPx ? maxPx / pic.widthPx : 1;
  const cx = Math.max(1, emu(ctx.units, pic.widthPx * scale));
  const cy = Math.max(1, emu(ctx.units, pic.heightPx * scale));
  const ext = pic.svgRel ? `<a:extLst><a:ext uri="${SVG_EXT}"><asvg:svgBlip r:embed="${pic.svgRel}"/></a:ext></a:extLst>` : '';
  return (
    '<w:r><w:drawing><wp:inline distT="0" distB="0" distL="0" distR="0">' +
    `<wp:extent cx="${cx}" cy="${cy}"/><wp:effectExtent l="0" t="0" r="0" b="0"/>` +
    `<wp:docPr id="${id}" name="${escapeAttr(name)}"${alt ? ` descr="${escapeAttr(alt)}"` : ''}${link ? `><a:hlinkClick r:id="${ctx.pkg.addLink(link)}"/></wp:docPr>` : '/>'}` +
    '<wp:cNvGraphicFramePr><a:graphicFrameLocks noChangeAspect="1"/></wp:cNvGraphicFramePr>' +
    '<a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/picture"><pic:pic>' +
    `<pic:nvPicPr><pic:cNvPr id="${id}" name="${escapeAttr(name)}"/><pic:cNvPicPr/></pic:nvPicPr>` +
    `<pic:blipFill><a:blip r:embed="${pic.rel}">${ext}</a:blip><a:stretch><a:fillRect/></a:stretch></pic:blipFill>` +
    `<pic:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="${cx}" cy="${cy}"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></pic:spPr>` +
    '</pic:pic></a:graphicData></a:graphic></wp:inline></w:drawing></w:r>'
  );
}

/** What a video without a poster shows: a play mark and the label the
 *  engine gives it ("\u25B6 Video 1.1"), linked to its address, which stays out
 *  of sight behind the words. Generated text, so it never reads back as an
 *  added paragraph. */
function videoPlaceholder(ctx: WriterContext, res: Resource): string {
  const url = res.video?.url;
  const type = ctx.resourceTypes.find((t) => t.id === res.typeId);
  const name = ctx.numbers.resources[res.id] ? resourceRefLabel({ resourceId: res.id, style: 'full' } as RefSpan, ctx.numbers, [res], ctx.resolved) : (type?.name ?? '');
  // The plain design shows the address too.
  const words = ctx.plain && name && url ? `${name} \u00b7 ${url}` : name || url || '';
  const text = words ? `\u25B6 ${words}` : '\u25B6';
  const frag = new FragmentBuilder();
  frag.push(text, new Array<number>(text.length).fill(-1), '', url);
  const runs = textRuns(text, url ? rPr({ style: STYLE.hyperlink }) : '');
  const linked = url ? `<w:hyperlink r:id="${ctx.pkg.addLink(url)}">${runs}</w:hyperlink>` : runs;
  return paragraph({ style: STYLE.figure }, ctx.log.wrap(linked, frag, { block: blockId(ctx), target: { kind: 'generated' }, range: [0, 0], role: 'video' }));
}

/** A video's address as a line of text under its poster (the plain
 *  design): generated, linked, kept with the caption. */
function videoAddress(ctx: WriterContext, url: string): string {
  const frag = new FragmentBuilder();
  frag.push(url, new Array<number>(url.length).fill(-1), '', url);
  const linked = `<w:hyperlink r:id="${ctx.pkg.addLink(url)}">${textRuns(url, rPr({ style: STYLE.hyperlink }))}</w:hyperlink>`;
  return paragraph({ style: STYLE.figure, keepNext: true }, ctx.log.wrap(linked, frag, { block: blockId(ctx), target: { kind: 'generated' }, range: [0, 0], role: 'video' }));
}

/** A `::resource` / `:::figure` block: picture or table, and caption. */
export function renderResource(ctx: WriterContext, b: ContentBlock, start: number, end: number, widthTwips: number): string {
  return resourceFigure(ctx, b.resourceId ?? '', b, start, end, widthTwips);
}

/** A resource a `:ref` floats, written where the text first cites it. */
export function renderFloatedResource(ctx: WriterContext, id: string, widthTwips: number): string {
  return resourceFigure(ctx, id, undefined, -1, -1, widthTwips);
}

/**
 * A resource as a figure: picture, video poster or table, and caption. `b`
 * is the block that shows it, with `[start, end)` its source; a resource a
 * `:ref` floats has no block (`b` undefined), and then what Word cannot
 * show leaves only its caption, never raw source.
 */
function resourceFigure(ctx: WriterContext, id: string, b: ContentBlock | undefined, start: number, end: number, widthTwips: number): string {
  const res = ctx.resources.get(id);
  if (!res) {
    if (!b) return '';
    ctx.warn('resourceMissing', `Resource "${id}" is not in the export: kept as source.`);
    return rawSdt(ctx, start, end, 'resource');
  }
  ctx.usedResources.add(id);
  const shown = res.kind === 'bitmap' || res.kind === 'svg' || res.kind === 'video' || (res.kind === 'table' && !!res.table);
  if (!shown && b) return rawSdt(ctx, start, end, res.kind);
  const renderBody = (): string => {
    if (!shown) return '';
    if (res.kind === 'table') return renderTable(ctx, res, widthTwips);
    const pic = ctx.media.get(id);
    const alt = ownWord(ctx, b, 'alt')?.text ?? res.altText ?? '';
    // A picture narrower than its slot stands where its placement puts it
    // (an ornament centred, a figure flush left).
    const slot = pictureSlot(ctx, res);
    const jc = slot.fraction < 1 ? slot.align : undefined;
    // As wide as its share of where it stands (a side figure keeps the
    // side column's width); it keeps its labels and caption with it.
    const room = (widthTwips * ctx.units.dpi) / 1440;
    // A plate (#1461) takes the text area's width whatever block shows it.
    const max = slot.plate ? ctx.textAreaPx : slot.side ? Math.min(room, slot.px) : room * slot.fraction;
    // The room the engine keeps above a figure (a body line), so the
    // picture does not touch the line before it; a caption set above
    // takes it instead. A small ornament (a fleuron closing a chapter)
    // keeps the space its paragraphs give it.
    const space = above || slot.fraction < 0.5 ? {} : { before: gapTwips(ctx) };
    // A video's picture (its poster, or the frame drawn in its place)
    // opens the video, as its QR code does in print.
    const link = res.kind === 'video' ? videoLink(res) : undefined;
    if (pic) return paragraph({ style: STYLE.figure, keepNext: true, ...space, ...(jc ? { jc } : {}) }, pictureRun(ctx, pic, id, alt, max, link)) + (ctx.plain && link ? videoAddress(ctx, link) : '') + figureLabels(ctx, b);
    return res.kind === 'video' ? videoPlaceholder(ctx, res) : '';
  };
  // Fragments are logged as they are written, so in the document's order:
  // a caption set above the table or picture is rendered first.
  const { above } = captionPlace(ctx, res);
  // A note under a caption follows it directly and on the same page: the
  // caption keeps with it and leaves the space after the figure to it.
  const noted = !above && !!(ownWord(ctx, b, 'note')?.text ?? res.note)?.trim();
  const caption = (): string => captionParagraph(ctx, b, res, 'caption', captionLabel(ctx, res), { ...(above ? { before: gapTwips(ctx) } : {}), ...(noted ? { keepNext: true, after: 0 } : {}) });
  let content: string;
  if (above) {
    const cap = caption();
    content = cap + renderBody();
  } else {
    const body = renderBody();
    content = body + caption();
  }
  // The note is set under the figure even when the caption is above it.
  const note = captionParagraph(ctx, b, res, 'note', '', above ? { keepNext: false } : {});
  const figure = blockSdt(ctx.nextSdtId(), `ptx:figure:${id}`, undefined, content + note || '<w:p/>');
  // A full-page plate (#1461) stands on a page of its own: a page break
  // before it and after it, as empty paragraphs the importer passes over.
  if (pictureSlot(ctx, res).plate) return thinParagraph({ pageBreakBefore: true, keepNext: true }) + figure + thinParagraph({ pageBreakBefore: true });
  return figure + figureGap(ctx, !!b && b.sourceStart !== b.sourceEnd);
}

/** The room the engine keeps between a figure and the text after it (the
 *  float gap, a body line): an empty paragraph that tall, which the
 *  importer passes over. Only for a figure its own block shows (`own`): a
 *  floated one stands between paragraphs that keep their own spacing. */
function figureGap(ctx: WriterContext, own: boolean): string {
  if (!own) return '';
  const line = gapTwips(ctx);
  return `<w:p><w:pPr><w:spacing w:before="0" w:after="0" w:line="${line}" w:lineRule="exact"/><w:ind w:firstLine="0"/><w:rPr><w:sz w:val="2"/><w:szCs w:val="2"/></w:rPr></w:pPr></w:p>`;
}

/** The float gap, twips: a body line (a sixth of an inch at least). */
function gapTwips(ctx: WriterContext): number {
  return Math.max(120, twips(ctx.units, ctx.resolved.bodyText.lineHeight, ctx.styles.bodyPx));
}
