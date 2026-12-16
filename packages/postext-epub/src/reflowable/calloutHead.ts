// The head of a box: the icon its style draws and the title its design
// sets, read from its head frame and written first in the box. Callouts
// whose style sets `design.setsContent` (#2252) are drawn as inline SVGs.
import { pathSvgData, textDots, tintHex, type ResolvedConfig, type VDTBlock, type VDTDesignBlock, type VDTDesignTextBlock, type VDTDesignTextRun } from 'postext';
import type { CalloutIcon, CalloutNode } from './model.js';
import type { BookModel } from './walk.js';
import { idOf, xmlAttr, xmlText } from './inline.js';
import { relativeHref } from './href.js';

const n = (v: number): string => String(Math.round(v * 100) / 100);
const JOINING_RE = /[\u0600-\u06FF\u0750-\u077F\u08A0-\u08FF\uFB50-\uFDFF\uFE70-\uFEFF]/;

/** Populate a box's head (`icon`/`title`), or its `drawn` overlay when its
 *  style enables `design.setsContent` (#2252). */
export function calloutHead(
  config: ResolvedConfig,
  block: VDTBlock,
  own: CalloutNode,
  book: Pick<BookModel, 'images' | 'tints' | 'turned'>,
  mirrored = false,
): void {
  if (block.callout?.turned) { own.turned = true; book.turned = true; }
  const style = own.styleId ? config.calloutStyles.find((s) => s.id === own.styleId) : undefined;
  if (style?.design?.enabled && style.design.setsContent && block.designOverlay && block.designOverlay.blocks.length > 0) {
    if (!own.drawn) own.drawn = collectDrawnCallout(block, book, mirrored);
    return;
  }
  own.icon ??= calloutIcon(config, block, own.styleId, book);
  const title = own.title === undefined ? calloutTitle(block, own.icon) : '';
  if (title) own.title = title;
}

function collectDrawnCallout(block: VDTBlock, book: Pick<BookModel, 'images' | 'tints'>, mirrored: boolean): NonNullable<CalloutNode['drawn']> {
  const blocks = block.designOverlay!.blocks;
  const seen = new Set<string>();
  const labels: string[] = [];
  for (const b of blocks) {
    if (b.kind === 'image' && b.fileId) {
      const tint = tintHex(b.tint);
      if (tint) {
        const tints = (book.tints ??= new Map());
        if (!tints.has(b.fileId)) tints.set(b.fileId, new Set());
        tints.get(b.fileId)!.add(tint);
      } else {
        book.images.add(b.fileId);
      }
    } else if (b.kind === 'text' && !b.artifact) {
      const raw = b.lines.map((l) => l.text).join(' ').replace(/\s+/g, ' ').trim();
      if (!raw || b.dotted) continue;
      // Skip repeated copies of an already-recorded model (e.g. 描红 tracing rows).
      const dedup = raw.length > 1 && [...raw].every((ch) => ch === raw[0]) ? raw[0]! : raw;
      if (!seen.has(dedup)) {
        seen.add(dedup);
        labels.push(dedup);
      }
    }
  }
  return { bbox: block.bbox, blocks, label: labels.join(' · '), ...(mirrored && { mirrored: true }) };
}

function designTextSvg(b: VDTDesignTextBlock, ox: number, oy: number, bw: number, mirrored: boolean): string[] {
  const out: string[] = [];
  const flipX = (x: number, w: number) => (mirrored ? bw - x - w : x);
  if (b.box) {
    const { backgroundColor, borderColor, borderWidthPx, borderRadiusPx } = b.box;
    const attrs = [`x="${n(flipX(b.bbox.x - ox, b.bbox.width))}"`, `y="${n(b.bbox.y - oy)}"`, `width="${n(b.bbox.width)}"`, `height="${n(b.bbox.height)}"`];
    if (borderRadiusPx > 0) attrs.push(`rx="${n(borderRadiusPx)}"`);
    attrs.push(`fill="${backgroundColor ? xmlAttr(backgroundColor) : 'none'}"`);
    if (borderColor && borderWidthPx > 0) attrs.push(`stroke="${xmlAttr(borderColor)}"`, `stroke-width="${n(borderWidthPx)}"`);
    out.push(`<rect ${attrs.join(' ')}/>`);
  }
  if (b.dotted) {
    let d = '';
    let rendered = true;
    for (const line of b.lines) {
      const runs = line.runs ?? [{ text: line.text, fontString: b.fontString, width: line.width }];
      const order = line.order && line.order.length === runs.length ? line.order : runs.map((_, i) => i);
      let x = b.bbox.x - ox + line.xOffset;
      const base = line.baselineY - oy;
      for (const i of order) {
        const run = runs[i]! as VDTDesignTextRun;
        if (!run.leader && !run.chip && run.text.trim()) {
          const found = textDots({
            text: run.text,
            font: run.fontString,
            spacingPx: b.dotted.spacingPx,
            letterSpacingPx: JOINING_RE.test(run.text) ? 0 : (b.letterSpacingPx ?? 0),
            rtl: run.rtl === true,
          });
          if (!found) {
            rendered = false;
            break;
          }
          const rx = flipX(x, run.width) + (run.inkOffset ?? 0);
          const ry = base + (run.baselineShift ?? 0);
          for (let k = 0; k < found.points.length; k += 2) {
            d += `M${n(rx + found.points[k]!)} ${n(ry + found.points[k + 1]!)}h.01`;
          }
        }
        x += run.width;
      }
      if (!rendered) break;
    }
    if (rendered) {
      if (d) out.push(`<path d="${d}" fill="none" stroke="${xmlAttr(b.color)}" stroke-width="${n(b.dotted.sizePx)}" stroke-linecap="round"/>`);
      return out;
    }
  }
  for (const line of b.lines) {
    if (!line.text.trim()) continue;
    const x = flipX(b.bbox.x - ox + line.xOffset, line.width);
    const y = line.baselineY - oy;
    const isRtl = b.direction === 'rtl' || Boolean(line.runs?.some((r) => r.rtl));
    const ls = !isRtl && b.letterSpacingPx ? `;letter-spacing:${n(b.letterSpacingPx)}px` : '';
    const op = b.dotted ? ' fill-opacity="0.45"' : '';
    const pos = isRtl
      ? `x="${n(x + line.width)}" y="${n(y)}" text-anchor="start" direction="rtl" unicode-bidi="isolate"`
      : `x="${n(x)}" y="${n(y)}"`;
    out.push(`<text ${pos} fill="${xmlAttr(b.color)}"${op} style="font:${xmlAttr(b.fontString)}${ls};white-space:pre">${xmlText(line.text)}</text>`);
  }
  return out;
}

/** Serialize a `setsContent` design callout as a responsive inline SVG (#2252). */
export function calloutDrawnXhtml(
  node: CalloutNode,
  imageHref: (fileId: string, tint?: string) => string | undefined,
  from: string,
): string {
  const drawn = node.drawn!;
  const { x: ox, y: oy, width: bw, height: bh } = drawn.bbox;
  const mirrored = Boolean(drawn.mirrored);
  const flipX = (x: number, w: number) => (mirrored ? bw - x - w : x);
  const parts: string[] = [];
  for (const b of drawn.blocks as readonly VDTDesignBlock[]) {
    if (b.kind === 'box') {
      const { backgroundColor, borderColor, borderWidthPx, borderRadiusPx } = b.box;
      const attrs = [`x="${n(flipX(b.bbox.x - ox, b.bbox.width))}"`, `y="${n(b.bbox.y - oy)}"`, `width="${n(b.bbox.width)}"`, `height="${n(b.bbox.height)}"`];
      if (borderRadiusPx > 0) attrs.push(`rx="${n(borderRadiusPx)}"`);
      attrs.push(`fill="${backgroundColor ? xmlAttr(backgroundColor) : 'none'}"`);
      if (borderColor && borderWidthPx > 0) attrs.push(`stroke="${xmlAttr(borderColor)}"`, `stroke-width="${n(borderWidthPx)}"`);
      parts.push(`<rect ${attrs.join(' ')}/>`);
    } else if (b.kind === 'rule') {
      const w = b.direction === 'vertical' ? b.thicknessPx : b.bbox.width;
      const h = b.direction === 'vertical' ? b.bbox.height : b.thicknessPx;
      parts.push(`<rect x="${n(flipX(b.bbox.x - ox, w))}" y="${n(b.bbox.y - oy)}" width="${n(w)}" height="${n(h)}" fill="${xmlAttr(b.color)}"/>`);
    } else if (b.kind === 'path') {
      const attrs = [`d="${pathSvgData(b.subpaths, ox, oy)}"`, `fill="${b.fill ? xmlAttr(b.fill) : 'none'}"`];
      if (b.fill && b.fillRule === 'evenodd') attrs.push('fill-rule="evenodd"');
      if (b.stroke && b.stroke.widthPx > 0) {
        attrs.push(`stroke="${xmlAttr(b.stroke.color)}"`, `stroke-width="${n(b.stroke.widthPx)}"`);
        if (b.stroke.dash && b.stroke.dash.length > 0) attrs.push(`stroke-dasharray="${b.stroke.dash.map(n).join(' ')}"`);
        if (b.stroke.cap && b.stroke.cap !== 'butt') attrs.push(`stroke-linecap="${b.stroke.cap}"`);
        if (b.stroke.join && b.stroke.join !== 'miter') attrs.push(`stroke-linejoin="${b.stroke.join}"`);
      }
      const el = `<path ${attrs.join(' ')}/>`;
      parts.push(mirrored ? `<g transform="translate(${n(bw)} 0) scale(-1 1)">${el}</g>` : el);
    } else if (b.kind === 'image' && b.fileId) {
      const href = imageHref(b.fileId, tintHex(b.tint));
      if (href) {
        parts.push(`<image href="${xmlAttr(relativeHref(from, href))}" x="${n(flipX(b.bbox.x - ox, b.bbox.width))}" y="${n(b.bbox.y - oy)}" width="${n(b.bbox.width)}" height="${n(b.bbox.height)}" preserveAspectRatio="xMidYMid meet"/>`);
      }
    } else if (b.kind === 'text') {
      parts.push(...designTextSvg(b, ox, oy, bw, mirrored));
    }
  }
  const cls = ['pt-callout', node.styleId && idOf('pt-callout-', node.styleId), 'pt-callout-drawn', node.turned && 'pt-turned', ...(node.cls ?? [])].filter(Boolean).join(' ');
  const aria = drawn.label ? ` aria-label="${xmlAttr(drawn.label)}"` : '';
  return `<aside class="${cls}"><svg xmlns="http://www.w3.org/2000/svg" class="pt-callout-drawing" direction="ltr" viewBox="0 0 ${n(bw)} ${n(bh)}" role="img"${aria}>${parts.join('')}</svg></aside>`;
}

/** The icon a box's style draws (`icon`), as its head frame `block`
 *  placed it: a picture by the frame's `iconFileId` (painted in the
 *  colour its overlay picture carries), a glyph, or a drawn shape. The
 *  picture is listed in `book`, with the colour it is painted in. */
export function calloutIcon(config: ResolvedConfig, block: VDTBlock, styleId: string | undefined, book: Pick<BookModel, 'images' | 'tints'>): CalloutIcon | undefined {
  const ic = config.calloutStyles.find((s) => s.id === styleId)?.icon;
  if (!ic) return undefined;
  if (ic.kind === 'glyph') return ic.glyph ? { kind: 'glyph', glyph: ic.glyph } : undefined;
  if (ic.kind === 'shape') return { kind: 'shape' };
  const fileId = ic.kind === 'resource' ? block.callout?.iconFileId : undefined;
  if (!fileId) return undefined;
  let tint: string | undefined;
  // A `#rrggbb` colour, as the HTML renderer takes it; any other value
  // leaves the picture in its own colours.
  for (const b of block.designOverlay?.blocks ?? []) if (b.kind === 'image' && b.fileId === fileId && tintHex(b.tint)) tint = tintHex(b.tint);
  if (tint) {
    const tints = (book.tints ??= new Map());
    if (!tints.has(fileId)) tints.set(fileId, new Set());
    tints.get(fileId)!.add(tint);
    return { kind: 'image', fileId, tint };
  }
  book.images.add(fileId);
  return { kind: 'image', fileId };
}

/** The title a box's design sets on its head frame: its texts, without
 *  the glyph of its icon, which is drawn as text but is no part of it. */
export function calloutTitle(block: VDTBlock, icon: CalloutIcon | undefined): string {
  const glyph = icon?.kind === 'glyph' ? icon.glyph : undefined;
  return (block.designOverlay?.blocks ?? [])
    .flatMap((b) => (b.kind === 'text' && !b.artifact ? [b.lines.map((l) => l.text).join(' ')] : []))
    .filter((t) => t !== glyph)
    .join(' ')
    .replace(/\s+/g, ' ')
    .trim();
}

/** A box's icon and title, first in the box: the icon floated beside the
 *  title by the stylesheet, decoration hidden from assistive technology.
 *  `imageHref` gives a picture's href (`tint`: its copy painted in that
 *  colour) relative to the package document; a picture the book does not
 *  carry is left out. `from`: the href of the file the box is in. */
export function calloutHeadXhtml(node: CalloutNode, imageHref: (fileId: string, tint?: string) => string | undefined, from: string): string {
  const title = node.title ? `<p class="pt-callout-title">${xmlText(node.title)}</p>\n` : '';
  const icon = node.icon;
  if (!icon) return title;
  if (icon.kind === 'image') {
    const href = imageHref(icon.fileId, icon.tint);
    return (href ? `<span class="pt-callout-icon" aria-hidden="true"><img src="${xmlAttr(relativeHref(from, href))}" alt=""/></span>\n` : '') + title;
  }
  if (icon.kind === 'glyph') return `<span class="pt-callout-icon" aria-hidden="true">${xmlText(icon.glyph)}</span>\n${title}`;
  return `<span class="pt-callout-icon" aria-hidden="true"></span>\n${title}`;
}
