// Laid-out lines back to running text: the segments of each line become
// inline items (formatting and links kept, justification and tracking
// dropped) and the lines of a paragraph are joined again — with a space
// where the line broke at one, with nothing after a hyphen the break added
// (which goes) or one the text carries (which stays), and with nothing
// between Chinese, Japanese or Thai characters, which break without spaces.

import type { CjkRegion, MathRender, VDTDropCap, VDTLine, VDTLineSegment, VDTRuby, VDTSwatch } from 'postext';
import { graphemesOf, hasSwatchShape, verticalRuns } from 'postext';
import { inlineMathXhtml } from './mathAccess.js';
import type { Format, InlineItem, LinkTarget } from './model.js';
import { RULES, isSynthSmallCaps, markSpace, ruledPieces, ruledSpace } from './ruled.js';
import { escapeAttr, escapeXml, stripInvalidXmlChars } from '../shared/xml.js';

/** What turning lines into items needs to know about their document. */
export interface InlineContext {
  /** Index of the chapter document (footnote ids are per document). */
  doc: number;
  /** Language of the text: a Catalan `l·l` broken as `l-` | `l` gets its
   *  middle dot back. */
  lang: string;
  /** Size (px) of the block's text, for formulas sized in ems. */
  basePx: number;
  /** A footnote marker was read: whether it is the note's first. */
  noteRef(id: string): boolean;
  /** The document is set in vertical lines: emphasis marks on the right
   *  of the text are the default side (`under right`, see `.pt-dots`). */
  vertical?: boolean;
  /** Vertical CJK text (#428, #2131): the short numbers (`uprightDigits`)
   *  and Japanese !? pairs the print sets in one upright cell, which carry no
   *  `tcy` flag (the renderers find them with `verticalRuns`), are
   *  written as `.pt-tcy` too. */
  tcy?: { region: CjkRegion; uprightDigits: number };
  /** The one-em space after a Japanese ？ or ！ (`cjk.spaceAfterQuestion`,
   *  #418) is on: the empty `autospace` segment after such a mark, which
   *  the print paints as space, is written as an ideographic space. */
  spaceAfterQuestion?: boolean;
  /** Emphasis marks other than the filled dot on the default side were
   *  read: the classes they need (`pt-dots-filled-sesame`, `pt-dots-over`…),
   *  for the stylesheet to define. */
  dotsClass?(cls: string): void;
}

/** Characters set without spaces between words: a line may break right
 *  before or after one with nothing between them. */
const UNSPACED = /[⺀-⿿　-〿぀-ヿ㄀-ㇿ㈀-鿿豈-﫿︰-﹏＀-￯฀-໿က-႟ក-៿\u{20000}-\u{3FFFF}]/u;

const HYPHENS = /[-‐]$/;

/** Size of a CSS font shorthand in px (16 when it has none). */
export function fontPx(fontString: string | undefined): number {
  const m = fontString ? /(?:^|\D)(\d+(?:\.\d+)?)px/.exec(fontString) : null;
  return m ? Number(m[1]) : 16;
}

/** An element id from any string: ASCII letters, digits, `-` and `_`
 *  kept, every other character written as `_<hex>` (so two ids never
 *  collide and the fragment needs no escaping in an href). */
export function idOf(prefix: string, raw: string): string {
  return prefix + raw.replace(/[^A-Za-z0-9_-]/gu, (c) => `_${c.codePointAt(0)!.toString(16)}`);
}

/** Text safe for an XML text node. */
export function xmlText(text: string): string {
  return escapeXml(stripInvalidXmlChars(text));
}

/** Text safe for an XML attribute value. */
export function xmlAttr(text: string): string {
  return escapeAttr(stripInvalidXmlChars(text));
}

function authoredLink(href: string): LinkTarget {
  if (href.startsWith('#') && href.length > 1) {
    let id = href.slice(1);
    try { id = decodeURIComponent(id); } catch { /* Keep it as written. */ }
    return id.startsWith('ref-') ? { kind: 'cite', id } : id.startsWith('gls-') ? { kind: 'gloss', id } : { kind: 'anchor', id };
  }
  return { kind: 'url', href };
}

/** Return the detached letter to the paragraph at its logical offset.
 *  Page markers and anchors take no space. An opening quote left on
 *  the body line keeps its own formatting before the styled letter. */
export function insertInitial(items: InlineItem[], cap: VDTDropCap, xhtml: string): void {
  let left = cap.plainStart;
  let i = 0;
  for (; i < items.length; i++) {
    const item = items[i]!;
    if (item.t === 'page' || item.t === 'anchor') continue;
    if (left === 0 || item.t !== 'text') break;
    if (item.text.length > left) {
      items.splice(i, 1, { ...item, text: item.text.slice(0, left) }, { ...item, text: item.text.slice(left) });
      i++;
      break;
    }
    left -= item.text.length;
  }
  const span: InlineItem = { t: 'raw', xhtml, ...(cap.href ? { link: authoredLink(cap.href) } : {}) };
  items.splice(i, 0, span);
  if (cap.spaceAfter) items.splice(i + 1, 0, { t: 'text', text: cap.spaceAfter, fmt: {} });
}

/** The link a segment carries: a `:ref` to a resource or an anchor, a
 *  Markdown link (`#id` being an anchor of the book), a footnote marker,
 *  an index page number. */
function linkOf(seg: VDTLineSegment, ctx: InlineContext): LinkTarget | undefined {
  if (seg.refResourceId !== undefined) {
    return seg.refAnchor ? { kind: 'anchor', id: seg.refResourceId } : { kind: 'resource', id: seg.refResourceId };
  }
  if (seg.href !== undefined) return authoredLink(seg.href);
  if (seg.footnoteId !== undefined) return { kind: 'note', doc: ctx.doc, id: seg.footnoteId, first: ctx.noteRef(seg.footnoteId) };
  if (seg.pageLink !== undefined) return { kind: 'page', bookIndex: seg.pageLink };
  return undefined;
}

/**
 * The classes beyond `pt-dots` that emphasis marks need (#428), '' for the
 * filled dot on the writing mode's default side (under horizontal text,
 * right of vertical text: the `.pt-dots` rule, Chinese practice). The
 * shape and fill: `pt-dots-<fill>-<shape>` (`pt-dots-filled-sesame`, the
 * Japanese 傍点). The side, in the flow frame as the layout gives it:
 * `pt-dots-over` (over horizontal text, right of vertical text) in a
 * horizontal document, `pt-dots-under` (under, left) in a vertical one.
 */
export function dotsClasses(dots: NonNullable<NonNullable<VDTLineSegment['cjkMarks']>['dots']>, vertical: boolean): string {
  const out: string[] = [];
  if (dots.style !== 'dot' || dots.fill !== 'filled') out.push(`pt-dots-${dots.fill}-${dots.style}`);
  if (dots.position !== (vertical ? 'over' : 'under')) out.push(`pt-dots-${dots.position}`);
  return out.join(' ');
}

function formatOf(seg: { bold?: boolean; italic?: boolean }, full?: VDTLineSegment, ctx?: InlineContext): Format {
  const fmt: Format = {};
  if (seg.bold) fmt.bold = true;
  if (seg.italic) fmt.italic = true;
  if (!full) return fmt;
  if (full.lang !== undefined && full.lang !== ctx?.lang) fmt.lang = full.lang;
  if (full.script) fmt.script = full.script;
  if (full.fontString?.includes('small-caps')) fmt.smallCaps = true;
  if (full.captionLabel) fmt.label = true;
  if (full.cjkMarks?.dots) {
    fmt.dots = true;
    const classes = dotsClasses(full.cjkMarks.dots, ctx?.vertical === true);
    if (classes) {
      fmt.dotsStyle = classes;
      for (const cls of classes.split(' ')) ctx?.dotsClass?.(cls);
    }
  }
  if (full.cjkMarks?.properName !== undefined) fmt.proper = full.cjkMarks.properName;
  if (full.cjkMarks?.bookTitle !== undefined) fmt.book = full.cjkMarks.bookTitle;
  if (full.cjkMarks?.sideline) fmt.side = { style: full.cjkMarks.sideline.style, position: full.cjkMarks.sideline.position };
  if (full.charStyle) fmt.charStyle = full.charStyle.style;
  if (full.mark) fmt.mark = { style: full.mark.style, id: full.mark.id };
  if (full.gloss) fmt.gloss = { role: full.gloss.role, n: full.gloss.n, ...(full.gloss.expansion !== undefined ? { expansion: full.gloss.expansion } : {}) };
  if (full.tcy) fmt.tcy = true;
  if (full.orientation) fmt.orientation = full.orientation;
  if (full.warichu) fmt.warichu = true;
  // A marker in the line gap, or one the layout moved to the right of a
  // vertical line (reduced, shifted, on the line: no superscript).
  if (full.sideMarker) fmt.note = 'side';
  else if (full.footnoteId !== undefined && full.baselineShift !== undefined && !full.script) fmt.note = 'right';
  return fmt;
}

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

export function round(n: number): number {
  return Math.round(n * 1000) / 1000;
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
function rawOf(seg: VDTLineSegment, ctx: InlineContext): string | undefined {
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

/** A ruby base and its reading, inside a `<ruby>`. */
function rubyPair(seg: VDTLineSegment, ctx: InlineContext): string {
  return `${wrapFormat(xmlText(seg.text), formatOf(seg, seg, { ...ctx, lang: '' }))}<rt>${xmlText(seg.ruby!.text)}</rt>`;
}

/** The annotation a ruby base belongs to, when the layout names it
 *  (`VDTRuby.id`, #422): the bases of one jukugo reading share it and go
 *  in one `<ruby>`, their readings alternating with them, so a reading
 *  system can let a reading run over its neighbour base. Without it,
 *  every base is a `<ruby>` of its own. */
function rubyGroupOf(ruby: VDTRuby): string | undefined {
  const id = (ruby as VDTRuby & { id?: unknown }).id;
  return typeof id === 'string' || typeof id === 'number' ? String(id) : undefined;
}

type RawItem = Extract<InlineItem, { t: 'raw' }>;

/** Joins `next`, a `<ruby>` of one base, to `last` when it holds bases of
 *  the same annotation with the same link: the bases of a jukugo word, on
 *  one line or across a line break (the ids are a block's, and a sink
 *  reads one block). Whether it did. */
function joinRuby(last: RawItem, next: RawItem): boolean {
  if (next.ruby === undefined || last.ruby !== next.ruby || linkKey(last.link) !== linkKey(next.link) || last.lvl !== next.lvl) return false;
  last.xhtml = last.xhtml.replace(/<\/ruby>$/, next.xhtml.replace(/^<ruby[^>]*>/, ''));
  return true;
}

/** Japanese marks a one-em space follows (`cjk.spaceAfterQuestion`). */
const QUESTION = /[？！‼⁇⁈⁉]$/u;
/** What takes no space after a ？ or ！: a closing bracket or another mark. */
const NO_AKI_BEFORE = /^[」』）〕］｝〉》】〙〗”’？！‼⁇⁈⁉]/u;

/** Whether the segment before `i` (a footnote marker glued to the mark
 *  aside) ends with a ？ or ！. */
function afterQuestion(segs: readonly VDTLineSegment[], i: number): boolean {
  for (let j = i - 1; j >= 0; j--) {
    const prev = segs[j]!;
    if (prev.footnoteId !== undefined) continue;
    return prev.kind === 'text' && QUESTION.test(prev.text);
  }
  return false;
}

/** `text` split at the runs vertical CJK sets in one upright cell
 *  (see {@link InlineContext.tcy}): `[text, tcy][]`, in order. */
export function tcyRuns(text: string, tcy: NonNullable<InlineContext['tcy']>): [string, boolean][] {
  if (!/[0-9!?！？]/.test(text)) return [[text, false]];
  const out: [string, boolean][] = [];
  for (const run of verticalRuns(graphemesOf(text), tcy.region, tcy.uprightDigits)) {
    const cell = run.glyph.orient === 'tcy';
    const last = out[out.length - 1];
    if (last && !cell && !last[1]) last[0] += run.text;
    else out.push([run.text, cell]);
  }
  return out;
}

/** A ruby base and its reading as a `<ruby>` of its own. */
function rubyOf(seg: VDTLineSegment, ctx: InlineContext): string {
  const { position, text } = seg.ruby!;
  const cls = [position === 'under' ? 'pt-ruby-under' : position === 'right' ? 'pt-ruby-right' : '', /[㄀-ㄯㆠ-ㆿ]/.test(text) ? 'pt-ruby-zhuyin' : ''].filter(Boolean).join(' ');
  // No <rp> fallback brackets: EPUB 3.3 discourages them (EPUBCheck HTM_055).
  return `<ruby${cls ? ` class="${cls}"` : ''}>${rubyPair(seg, ctx)}</ruby>`;
}

/** The glossary use (#1988) a space at `i` lies inside: the one of the
 *  words on both sides of it, if they share one. */
function glossSpace(segs: readonly VDTLineSegment[], i: number): Format['gloss'] {
  const before = segs[i - 1]?.gloss;
  const after = segs[i + 1]?.gloss;
  if (!before || !after || before.n !== after.n) return undefined;
  return { role: before.role, n: before.n, ...(before.expansion !== undefined ? { expansion: before.expansion } : {}) };
}

/** `inner` inside the elements and classes of `fmt`. */
export function wrapFormat(inner: string, fmt: Format): string {
  let cls = '';
  if (fmt.smallCaps) cls += ' pt-sc';
  if (fmt.label) cls += ' pt-label';
  if (fmt.dots) cls += fmt.dotsStyle ? ` pt-dots ${fmt.dotsStyle}` : ' pt-dots';
  if (fmt.proper !== undefined && fmt.proper !== false) cls += ' pt-proper';
  if (fmt.book !== undefined && fmt.book !== false) cls += ' pt-book';
  if (fmt.side) cls += ` pt-side${fmt.side.position === 'over' ? ' pt-side-over' : ''}${fmt.side.style !== 'solid' ? ` pt-side-${fmt.side.style}` : ''}`;
  if (fmt.tcy) cls += ' pt-tcy';
  if (fmt.orientation) cls += ` pt-${fmt.orientation}`;
  if (fmt.warichu) cls += ' pt-warichu';
  if (fmt.done) cls += ' pt-done';
  if (fmt.charStyle !== undefined) cls += ` ${idOf('pt-cs-', fmt.charStyle)}`;
  let out = cls ? `<span class="${cls.slice(1)}">${inner}</span>` : inner;
  // A marker in the line gap: a box of no advance from which it runs back
  // over the character it marks (see `.pt-note-side`).
  if (fmt.note === 'side') out = `<span class="pt-note-side"><span>${out}</span></span>`;
  else if (fmt.note === 'right') out = `<span class="pt-note-right">${out}</span>`;
  if (fmt.script) out = `<${fmt.script}>${out}</${fmt.script}>`;
  if (fmt.strike) out = `<s>${out}</s>`;
  if (fmt.underline) out = `<u>${out}</u>`;
  if (fmt.italic) out = `<em>${out}</em>`;
  if (fmt.bold) out = `<strong>${out}</strong>`;
  if (fmt.mark) out = `<mark class="${fmt.mark.style ? `pt-mk ${idOf('pt-mk-', fmt.mark.style)}` : 'pt-mk'}">${out}</mark>`;
  if (fmt.gloss) out = fmt.gloss.role === 'abbr' && fmt.gloss.expansion !== undefined ? `<abbr title="${xmlAttr(fmt.gloss.expansion)}">${out}</abbr>` : `<dfn>${out}</dfn>`;
  if (fmt.lang) out = `<span lang="${xmlAttr(fmt.lang)}" xml:lang="${xmlAttr(fmt.lang)}">${out}</span>`;
  return out;
}

/** `text` (which starts at `start` in its segment's text) without the
 *  characters at `offsets` (into the segment's text, ascending). */
function dropOffsets(text: string, offsets: readonly number[], start: number): string {
  let out = '';
  let last = 0;
  for (const offset of offsets) {
    const i = offset - start;
    if (i < last || i >= text.length) continue;
    out += text.slice(last, i);
    last = i + 1;
  }
  return out + text.slice(last);
}

/** The text items of one line, in logical order. */
export function lineItems(line: VDTLine, ctx: InlineContext, segments = line.segments): InlineItem[] {
  const out: InlineItem[] = [];
  const segs = segments ?? (line.text ? [{ kind: 'text', text: line.text, width: 0 } as VDTLineSegment] : []);
  // A line the engine read for directions (#369) gives each segment its
  // embedding level: odd when `rtl`, `level` when past 1, else 0. Lines
  // with no right-to-left run carry none, and their items none either.
  const bidi = (line.segments ?? segs).some((s) => s.rtl || s.level !== undefined);
  const lvlOf = (seg: VDTLineSegment): { lvl?: number } => (bidi ? { lvl: seg.level ?? (seg.rtl ? 1 : 0) } : {});
  // The tatweels kashida justification inserted (#375) are print
  // justification: a reading system justifies the text itself. A tatweel
  // the author typed is not among a segment's `kashida` offsets and stays.
  // A line counted as stretched with no offsets on its segments comes from
  // a layout older than the offsets: every tatweel on it goes. (The whole
  // line decides: `segments` may be a part of it, a poem's hemistich.)
  const offsets = (line.segments ?? segs).some((s) => s.kashida !== undefined && s.kashida.length > 0);
  let first = true;
  // Where the part before the next tab starts (#622).
  let partFrom = 0;
  for (const [i, seg] of segs.entries()) {
    // A tab at its stop (#622): the stop, its leader read off the segment
    // after it; the leader and the gap after it are print only.
    if (seg.tab) {
      const leader = segs[i + 1]?.leader;
      const more = segs.some((s, j) => j > i && s.tab !== undefined);
      const fill = leader !== undefined || (seg.tab.align !== 'start' && !more);
      let width = 0;
      for (let k = partFrom; k <= i; k++) if (!segs[k]!.leader) width += segs[k]!.width;
      out.push({ t: 'tab', fill, ...(leader ? { leader } : {}), ...(ctx.basePx > 0 ? { minEm: width / ctx.basePx, ...(!fill && seg.tab.align !== 'start' ? { align: seg.tab.align, atEm: seg.tab.at / ctx.basePx } : {}) } : {}) });
      partFrom = i + 1;
      continue;
    }
    if (seg.leader || (line.tabbed && seg.kind === 'space' && seg.text === '')) {
      partFrom = i + 1;
      continue;
    }
    const link = linkOf(seg, ctx);
    const raw = rawOf(seg, ctx);
    if (raw !== undefined) {
      // The bases of one annotation share a `<ruby>`, their readings
      // alternating with them (#428).
      const group = seg.ruby && raw.startsWith('<ruby') ? rubyGroupOf(seg.ruby) : undefined;
      // Chip placeholders (\uE1A0) are PUA/LTR; omit their placeholder bidi level (#2266).
      const item: RawItem = { t: 'raw', xhtml: raw, ...(link ? { link } : {}), ...(seg.chip ? {} : lvlOf(seg)), ...(group !== undefined ? { ruby: group } : {}) };
      const last = out[out.length - 1];
      if (!(last?.t === 'raw' && joinRuby(last, item))) out.push(item);
      first = false;
      continue;
    }
    if (seg.kind === 'space') {
      // The one-em space after a Japanese ？ or ！ (#418) is space the
      // text needs; a Han–Latin space or a ruby gap is the print's
      // spacing, which a reading system makes itself.
      const aki = ctx.spaceAfterQuestion === true && seg.autospace === true && afterQuestion(segs, i) ? '\u3000' : '';
      const text = seg.labelTab ? ' ' : seg.text.length > 0 ? seg.text : seg.autospace ? aki : ' ';
      // Bridge spaces inside struck/underlined runs, glossary uses (#1988) and highlight marks (#2273).
      const fmt: Format = {};
      for (const key of RULES) if (ruledSpace(segs, i, key)) fmt[key] = true;
      const gloss = glossSpace(segs, i);
      if (gloss) {
        const a = segs[i - 1]?.runs?.at(-1) ?? segs[i - 1], b = segs[i + 1]?.runs?.[0] ?? segs[i + 1];
        fmt.gloss = gloss; if (a?.italic && b?.italic) fmt.italic = true; if (a?.bold && b?.bold) fmt.bold = true;
      }
      const mark = markSpace(segs, i); if (mark) fmt.mark = mark;
      if (text) out.push({ t: 'text', text, fmt, ...(link ? { link } : {}), ...lvlOf(seg) });
      continue;
    }
    if (seg.kind !== 'text') continue;
    const runs = seg.runs && seg.runs.length > 0 ? seg.runs : [{ text: seg.text, bold: seg.bold, italic: seg.italic }];
    // Where each run starts in the segment's text (kashida offsets).
    let at = 0;
    for (const run of runs) {
      let text = run.text;
      const start = at;
      at += run.text.length;
      if (offsets) {
        if (seg.kashida) text = dropOffsets(text, seg.kashida, start);
      } else if (line.kashida) {
        text = text.replace(/ـ/g, '');
      }
      // Drop the repeated hyphen of a compound broken at its hyphen ("vencer-" | "-se").
      if (first && line.repeatedHyphen) text = text.replace(/^-/, '');
      first = false;
      if (!text) continue;
      const sameText = text === run.text;
      const fmt = formatOf(run, seg, ctx);
      if (isSynthSmallCaps(seg, text, ctx.basePx, fontPx(seg.fontString))) { text = text.toLowerCase(); fmt.smallCaps = true; }
      const pieces = sameText ? ruledPieces(seg, text, start, fmt) : undefined;
      if (pieces) {
        for (const [part, f] of pieces) out.push({ t: 'text', text: part, fmt: f, ...(link ? { link } : {}), ...lvlOf(seg) });
        continue;
      }
      if (ctx.tcy && !fmt.tcy && !fmt.orientation) {
        for (const [part, cell] of tcyRuns(text, ctx.tcy)) {
          out.push({ t: 'text', text: part, fmt: cell ? { ...fmt, tcy: true } : fmt, ...(link ? { link } : {}), ...lvlOf(seg) });
        }
        continue;
      }
      out.push({ t: 'text', text, fmt, ...(link ? { link } : {}), ...lvlOf(seg) });
    }
  }
  return out;
}

/** Text runs flowing into one paragraph (or heading, list item, cell…). */
export interface TextSink {
  inl: InlineItem[];
  /** The last line appended, which decides how the next one joins. */
  prev?: VDTLine;
}

function lastText(inl: InlineItem[]): Extract<InlineItem, { t: 'text' }> | undefined {
  for (let i = inl.length - 1; i >= 0; i--) {
    const item = inl[i]!;
    if (item.t === 'text') return item;
    if (item.t === 'raw') return undefined;
  }
  return undefined;
}

const firstCp = (s: string): string => (s.charCodeAt(0) >= 0xd800 && s.charCodeAt(0) <= 0xdbff && s.length > 1 && s.charCodeAt(1) >= 0xdc00 && s.charCodeAt(1) <= 0xdfff ? s.slice(0, 2) : s[0]!);
const lastCp = (s: string): string => (s.length === 0 ? '' : s.charCodeAt(s.length - 1) >= 0xdc00 && s.charCodeAt(s.length - 1) <= 0xdfff && s.length > 1 && s.charCodeAt(s.length - 2) >= 0xd800 && s.charCodeAt(s.length - 2) <= 0xdbff ? s.slice(-2) : s[s.length - 1]!);

function lastChar(inl: InlineItem[]): string {
  for (let i = inl.length - 1; i >= 0; i--) {
    const item = inl[i]!;
    if (item.t === 'text' && item.text.length > 0) return lastCp(item.text);
    if (item.t === 'raw') {
      if (item.xhtml === '<br/>' || item.xhtml.startsWith('<ruby') || item.xhtml.startsWith('<span class="pt-kunten"')) return '';
      return 'x';
    }
  }
  return '';
}

function firstChar(items: InlineItem[]): string {
  for (const item of items) {
    if (item.t === 'text' && item.text.length > 0) return firstCp(item.text);
    if (item.t === 'raw') return 'x';
  }
  return '';
}

/** Append a line to `sink`, joined to the line before it (or after a line
 *  break, `hardBreak`: a line the author ended). `before` (page starts,
 *  anchors) goes right before the line's text. */
export function appendLine(sink: TextSink, line: VDTLine, ctx: InlineContext, before: InlineItem[] = [], segments?: VDTLineSegment[], hardBreak = false): void {
  const items = lineItems(line, ctx, segments);
  const prev = sink.prev;
  // A line after a forced break inside a paragraph (#620) opens a line of
  // its own in the reflowed text too, across a column or page break.
  if ((hardBreak || prev?.hardBreak) && sink.inl.length > 0) {
    sink.inl.push({ t: 'raw', xhtml: '<br/>' });
  } else if (prev && sink.inl.length > 0) {
    const last = lastText(sink.inl);
    const tail = last ? lastCp(last.text) : lastChar(sink.inl);
    if (prev.hyphenated) {
      // The break added the hyphen the line ends on, unless the text has
      // it (a compound) or the line ends at a dash or inside a URL.
      if (!prev.hardHyphen && last && HYPHENS.test(last.text)) {
        last.text = last.text.slice(0, -1);
        // Catalan: `il-` | `lusió` was `il·lusió` (the hyphen took the
        // middle dot's place).
        if (/^ca\b/i.test(ctx.lang) && /[lL]$/.test(last.text) && /^[lL]/.test(firstChar(items))) last.text += '·';
      }
    } else if (tail && !/\s/.test(tail) && !HYPHENS.test(tail)) {
      const next = firstChar(items);
      const brokeAtSpace = prev.plainEnd !== undefined && line.plainStart !== undefined && line.plainStart > prev.plainEnd;
      if (next && !/\s/.test(next) && ((!UNSPACED.test(tail) && !UNSPACED.test(next)) || brokeAtSpace)) {
        sink.inl.push({ t: 'text', text: ' ', fmt: {} });
      } else if (next && ctx.spaceAfterQuestion && QUESTION.test(tail) && !NO_AKI_BEFORE.test(next)) {
        // A ？ or ！ that ended a printed line, where its space went (#418).
        sink.inl.push({ t: 'text', text: '\u3000', fmt: {} });
      }
    }
  }
  // A jukugo word the line break cut goes on in the same `<ruby>`.
  const last = sink.inl[sink.inl.length - 1];
  if (before.length === 0 && last?.t === 'raw' && items[0]?.t === 'raw' && joinRuby(last, items[0])) items.shift();
  sink.inl.push(...before, ...items);
  sink.prev = line;
}

/** Append every line of a block (or of a fragment of one). A line marked
 *  the paragraph's last with more lines after it in the same fragment
 *  ended at a line break the author typed. Empty lines padded under a QR
 *  link note to match the code's print height are dropped (#2268). */
export function appendLines(sink: TextSink, lines: readonly VDTLine[], ctx: InlineContext, beforeLine?: (line: VDTLine, i: number) => InlineItem[]): void {
  const src = lines[0]?.qr ? lines.filter((l, i) => i === 0 || (l.segments?.length ?? 0) > 0 || l.text.length > 0) : lines;
  src.forEach((line, i) => appendLine(sink, line, ctx, beforeLine?.(line, i) ?? [], undefined, i > 0 && src[i - 1]!.isLastLine === true));
}

/** The plain text of inline items (labels, titles, alt text). */
export function plainText(inl: readonly InlineItem[]): string {
  return inl.map((i) => (i.t === 'text' ? i.text : '')).join('').replace(/\s+/g, ' ').trim();
}

/** A space with no link of its own between two runs that share one takes
 *  it, so linked words separated by spaces stay one link. */
export function bridgeLinks(inl: InlineItem[]): InlineItem[] {
  for (let i = 1; i < inl.length - 1; i++) {
    const item = inl[i]!;
    if (item.t !== 'text' || item.link || /\S/.test(item.text)) continue;
    const a = inl[i - 1]!;
    const b = inl[i + 1]!;
    if ((a.t === 'text' || a.t === 'raw') && (b.t === 'text' || b.t === 'raw') && a.link && b.link && linkKey(a.link) === linkKey(b.link)) {
      inl[i] = { ...item, link: a.link };
    }
  }
  // Likewise a plain space between two runs in one format (two bold words)
  // takes their format, so they make one element.
  for (let i = 1; i < inl.length - 1; i++) {
    const item = inl[i]!;
    if (item.t !== 'text' || /\S/.test(item.text)) continue;
    const fk = formatKey(item.fmt);
    const a = inl[i - 1]!, b = inl[i + 1]!;
    if (fk !== EMPTY_FORMAT_KEY && (!item.fmt.mark || fk !== formatKey({ mark: item.fmt.mark }))) continue;
    if (a.t === 'text' && b.t === 'text' && linkKey(a.link) === linkKey(b.link) && linkKey(item.link) === linkKey(a.link) && formatKey(a.fmt) === formatKey(b.fmt)) {
      inl[i] = { ...item, fmt: a.fmt };
    }
  }
  return inl;
}

export function linkKey(link: LinkTarget | undefined): string {
  if (!link) return '';
  switch (link.kind) {
    case 'url': return `u:${link.href}`;
    case 'anchor': return `a:${link.id}`;
    case 'cite': return `c:${link.id}`;
    case 'gloss': return `g:${link.id}`;
    case 'resource': return `r:${link.id}`;
    case 'note': return `n:${link.doc}:${link.id}:${link.first ? 1 : 0}`;
    case 'page': return `p:${link.bookIndex}`;
  }
}

export function formatKey(fmt: Format): string {
  return `${fmt.bold ? 'b' : ''}|${fmt.italic ? 'i' : ''}|${fmt.script ?? ''}|${fmt.smallCaps ? 'c' : ''}|${fmt.label ? 'l' : ''}|${fmt.dots ? `d${fmt.dotsStyle ?? ''}` : ''}|${fmt.proper !== undefined && fmt.proper !== false ? `p${typeof fmt.proper === 'number' ? fmt.proper : ''}` : ''}|${fmt.book !== undefined && fmt.book !== false ? `k${typeof fmt.book === 'number' ? fmt.book : ''}` : ''}|${fmt.side ? `s${fmt.side.style}${fmt.side.position}` : ''}|${fmt.tcy ? 't' : ''}|${fmt.orientation ?? ''}|${fmt.warichu ? 'w' : ''}|${fmt.done ? 'x' : ''}|${fmt.lang ?? ''}|${fmt.strike ? 's' : ''}|${fmt.underline ? 'u' : ''}|${fmt.charStyle ?? ''}|${fmt.mark ? `m${fmt.mark.id}:${fmt.mark.style}` : ''}|${fmt.gloss ? `g${fmt.gloss.n}` : ''}`;
}
const EMPTY_FORMAT_KEY = formatKey({});
