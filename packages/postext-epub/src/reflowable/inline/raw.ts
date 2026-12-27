// Segments that are no plain text run: formulas, swatches, chips,
// kanbun marks and ruby.

import type { MathRender, VDTLineSegment, VDTSwatch } from 'postext';
import { hasSwatchShape } from 'postext';
import { inlineMathXhtml } from '../mathAccess.js';
import { idOf, xmlText, xmlAttr, round } from './text.js';
import type { InlineContext } from './context.js';
import { formatOf, wrapFormat } from './format.js';
import { rubyOf } from './ruby.js';

/** A formula's SVG as XML a content document can embed: namespaces
 *  declared, MathJax's `data-*` attributes and HTML entities gone, sized
 *  in ems of the surrounding text so it scales with the reader's font. */
export function mathSvg(render: MathRender, basePx: number, inline: boolean): string {
  const em = (px: number) => `${round(px / basePx)}em`;
  const vb = render.viewBox;
  let body = render.svg.replace(/^[\s\S]*?<svg\b[^>]*>/, '').replace(/<\/svg>\s*$/, '');
  body = body
    // A whitespace run is matched whole and kept unless an attribute
    // follows it: `/\s+data-…/g` retries from every blank of a long run.
    .replace(/(\s+)(data-[\w-]+="[^"]*")?/g, (m: string, _ws: string, attr: string | undefined) => (attr ? '' : m))
    .replace(/&nbsp;/g, '&#160;')
    .replace(/&(?!(?:amp|lt|gt|quot|apos|#\d+|#x[0-9a-fA-F]+);)/g, '&amp;');
  const xlink = /\bxlink:/.test(body) ? ' xmlns:xlink="http://www.w3.org/1999/xlink"' : '';
  const align = inline ? ` style="vertical-align:${round(-render.depthPx / basePx)}em"` : '';
  return `<svg xmlns="http://www.w3.org/2000/svg"${xlink} viewBox="${vb.minX} ${vb.minY} ${vb.width} ${vb.height}" width="${em(render.widthPx)}" height="${em(render.heightPx)}"${align} aria-hidden="true" focusable="false">${body}</svg>`;
}

/** The declarations a swatch with a shape of its own adds (#1104), each
 *  after a `;`, in ems of the text (`basePx`): its side, outline, corners
 *  and the gap after it. */
function swatchShapeCss(swatch: VDTSwatch, width: number, basePx: number): string {
  const em = (px: number): string => `${round(px / Math.max(1, basePx))}em`;
  const side = Math.min(swatch.side ?? width, width);
  const out: string[] = [`width:${em(side)}`, `height:${em(side)}`, 'box-sizing:border-box'];
  if (swatch.borderWidth !== undefined) out.push(swatch.borderWidth > 0 ? `border-width:${em(swatch.borderWidth)}` : 'border:none');
  if (swatch.borderColor) out.push(`border-color:${xmlAttr(swatch.borderColor)}`);
  if (swatch.radius) out.push(`border-radius:${em(swatch.radius)}`);
  if (width - side > 0.01) out.push(`margin-inline-end:${em(width - side)}`);
  return out.map((d) => `;${d}`).join('');
}

/** The markup of a segment that is no plain text run, or undefined. */
export function rawOf(seg: VDTLineSegment, ctx: InlineContext): string | undefined {
  if (seg.kind === 'math' && seg.mathRender) {
    return inlineMathXhtml(seg.mathRender.tex, mathSvg(seg.mathRender, ctx.basePx, true));
  }
  if (seg.kind === 'swatch' && seg.swatch?.icon) {
    // An inline symbol (#1058): its glyph or a line sample in the reader's
    // text; a picture is read as its alternative text in brackets (the
    // reflowable book does not carry the pictures of symbols).
    const icon = seg.swatch.icon;
    const name = icon.alt ? `role="img" aria-label="${xmlAttr(icon.alt)}"` : 'aria-hidden="true"';
    // A glyph that reaches below the baseline (#1248) is lowered as much.
    const drop = icon.dropPx ? `vertical-align:-${round(icon.dropPx / Math.max(1, ctx.basePx))}em;` : '';
    const color = (icon.color ? `color:${xmlAttr(icon.color)};` : '') + drop;
    if (icon.kind === 'glyph' && icon.glyph) return `<span class="pt-icon" ${name}${color ? ` style="${color}"` : ''}>${xmlText(icon.glyph)}</span>`;
    if (icon.kind === 'line') {
      // Styled in place: the book's stylesheet stays what it was.
      const style = `display:inline-block;width:1.5em;height:0;border-top:0.09em ${icon.line ?? 'solid'} currentColor;vertical-align:0.3em;${color}`;
      return `<span class="pt-icon" ${name} style="${style}"></span>`;
    }
    return icon.alt ? `<span class="pt-icon">[${xmlText(icon.alt)}]</span>` : '';
  }
  if (seg.kind === 'swatch') {
    const color = seg.swatch?.color;
    const shape = seg.swatch && hasSwatchShape(seg.swatch) ? swatchShapeCss(seg.swatch, seg.width, ctx.basePx) : '';
    return color
      ? `<span class="pt-swatch" role="img" aria-label="${xmlAttr(color)}" style="background-color:${xmlAttr(color)}${shape}"></span>`
      : `<span class="pt-swatch" role="img" aria-label="?"${shape ? ` style="${shape.slice(1)}"` : ''}></span>`;
  }
  if (seg.chip) {
    // A chip an exercise is answered on (#1231) says where for the
    // exercise script; a blank holds an input, never its answer.
    const ex = seg.chip.exercise;
    const data = ex ? ` data-pt-ex="${ex.ex}" data-pt-slot="${xmlAttr(ex.slot)}"` : '';
    const cls = `pt-chip pt-chip-${idOf('', seg.chip.styleId)}${ex ? ' pt-ex-slot' : ''}`;
    // The readings of its ruby words (#1244): the chip is their base.
    const readings = seg.chip.readings?.map((r) => r.text).join(' ');
    const withReadings = (html: string): string => (readings ? `<ruby>${html}<rt>${xmlText(readings)}</rt></ruby>` : html);
    if (seg.chip.blank) {
      const width = round(seg.chip.boxWidth / ctx.basePx);
      return withReadings(`<span class="${cls} pt-ex-blank"${data} style="width:${width}em">` +
        `<input type="text" class="pt-ex-input" autocomplete="off" aria-label="${xmlAttr(seg.chip.blankLabel ?? 'blank')}"/></span>`);
    }
    const runs = seg.chip.runs.map((r) => wrapFormat(xmlText(r.text), formatOf(r))).join('');
    const empty = runs.trim().length === 0 ? ' pt-chip-empty' : '';
    return withReadings(`<span class="${cls}${empty}"${data}>${runs}</span>`);
  }
  if (seg.kunten) {
    // Kanbun marks (#430), set inline as JIS X 4051 sets the 返り点 after
    // their character: the 送り仮名 raised (right of vertical text), read
    // after the character; the 返り点 lowered (left of it) and a 竪点 as
    // a hyphen, neither read.
    const k = seg.kunten;
    const base = seg.ruby ? rubyOf(seg, ctx) : wrapFormat(xmlText(seg.text), formatOf(seg, seg, ctx));
    return `<span class="pt-kunten">${base}`
      + (k.okuri ? `<span class="pt-okuri">${xmlText(k.okuri)}</span>` : '')
      + (k.kaeri ? `<span class="pt-kaeri" aria-hidden="true">${xmlText(k.kaeri)}</span>` : '')
      + (k.tate ? '<span class="pt-tate" aria-hidden="true">‐</span>' : '')
      + '</span>';
  }
  if (seg.ruby) return rubyOf(seg, ctx);
  return undefined;
}
