// The book stylesheet's rules for callouts, composed pages' frames, exercise
// boxes and paragraph styles (#1276: split out of css.ts).
import { rule, ALIGN, TRACKED_LIGATURES, hexLuminance, legibleOnLight, LIGHT_INK_LUMINANCE, DARK_PAGE_INK_LUMINANCE, darkPageFallback } from './helpers.js';
import { idOf, round } from '../inline.js';
import { isCornerRadii, type CornerRadius, type Dimension, uniformRadius, type ResolvedConfig, type ColorValue, type ResolvedBodyTextConfig, resolveGradientFill, gradientCss } from 'postext';
import type { StylesheetOptions, CssRule } from './types.js';

/** What createBoxRules takes from bookStylesheet. */
export interface BoxRulesDeps {
  config: ResolvedConfig;
  options: StylesheetOptions;
  dpi: number;
  body: ResolvedBodyTextConfig;
  bodyPx: number;
  fam: (f: string) => string;
  em: (d: Dimension, basePx?: number) => string;
  lh: (d: Dimension, fontPx: number) => string;
  color: (c: ColorValue | undefined, prop?: string) => string | undefined;
  px: (d: Dimension, basePx?: number) => number;
  spacingEm: (spacing: boolean | Dimension | undefined, lineHeight: Dimension, basePx?: number) => number;
  rtl: boolean;
  out: (string | CssRule)[];
}

/** Whether a side of a box (a stripe's, a corner icon's) is the end of
 *  its lines: `'right'`, `'end'`, or `'outer'`, which a book without pages
 *  takes as a recto's. */
function atLineEnd(side: string): boolean {
  return side === 'right' || side === 'end' || side === 'outer';
}

export function createBoxRules(deps: BoxRulesDeps) {
  const {
    config, options, dpi, body, bodyPx, fam, em, lh, color, px, spacingEm, rtl, out
  } = deps;
  // --- callouts ------------------------------------------------------------
  const v = Boolean(options.vertical);
  const { darkPage, ink: darkInk } = darkPageFallback(config.page.backgroundColor);
  const paraMax = darkPage ? DARK_PAGE_INK_LUMINANCE : LIGHT_INK_LUMINANCE;
  const headingMax = darkPage ? DARK_PAGE_INK_LUMINANCE : 0.85;
  const bm = (start: string, end?: string) => (v
    ? (end === undefined || end === start ? `margin: 0 ${start}` : `margin: 0 ${start} 0 ${end}`)
    : (end === undefined ? `margin: ${start} 0` : `margin: ${start} 0 ${end}`));
  const defPad = v ? 'padding: 1em 0.75em' : 'padding: 0.75em 1em';
  out.push(rule('aside.pt-callout', [bm('1em'), defPad, 'page-break-inside: avoid']));
  out.push(rule('aside.pt-callout > aside.pt-callout:first-child', ['margin-block-start: 0']));
  out.push(rule('aside.pt-callout-drawn', ['padding: 0', 'border: none', 'background: none']));
  out.push(rule('svg.pt-callout-drawing', ['display: block', 'width: 100%', 'height: auto']));
  if (options.turned) out.push(rule('aside.pt-turned', ['transform: rotate(180deg)']));
  const bodyHang = body.hangingIndent && px(body.firstLineIndent) > 0;
  out.push(rule('.pt-callout-title', ['font-weight: bold', 'text-indent: 0', bodyHang && 'padding-inline-start: 0', 'margin-block-end: 0.4em']));
  // Match Canvas/PDF/HTML (#2020, #2384): when `indentFirstInBox` is false
  // (default when `indentAfterHeading` is false), the opening paragraph of a
  // callout starts flush rather than inheriting the body's first-line indent.
  if (!body.indentFirstInBox && !bodyHang && px(body.firstLineIndent) > 0) {
    out.push(rule(
      'aside.pt-callout > p:first-child, aside.pt-callout > .pt-callout-title + p, aside.pt-callout > .pt-callout-icon + p',
      ['text-indent: 0'],
    ));
  }
  // A composed page's frames (#862): blocks of its section, in Markdown
  // order; a frame set in a callout style is drawn as its box.
  if (options.composed) {
    out.push(rule('section.pt-composed', ['margin-block: 1em']));
    out.push(rule('div.pt-frame', [bm('0', '1em')]));
    // A frame set in a writing mode of its own (#960): its lines run along
    // the length written on the box (`height` for a vertical frame).
    out.push(rule('div.pt-frame-vertical', ['writing-mode: vertical-rl', '-epub-writing-mode: vertical-rl', '-webkit-writing-mode: vertical-rl']));
    out.push(rule('div.pt-frame-horizontal', ['writing-mode: horizontal-tb', '-epub-writing-mode: horizontal-tb', '-webkit-writing-mode: horizontal-tb']));
    out.push(rule('div.pt-frame.pt-callout', [defPad, 'page-break-inside: avoid']));
  }
  const frameStyles = new Set(options.composed?.frameStyles ?? []);
  // The boxes an exercise is set in (#1244): its own frameless one, or the
  // box style its exercise style names. An exercise is a `div` group.
  const exerciseFrames = new Set((config.exerciseSettings?.styles ?? []).flatMap((st) => (st.box ? [st.box] : [])));
  for (const s of config.calloutStyles) {
    const cls = idOf('pt-callout-', s.id);
    // The box's selector, and the frames' set in its style (#862).
    const sels = frameStyles.has(s.id) ? [`aside.${cls}`, `div.pt-frame.${cls}`] : [`aside.${cls}`];
    if (exerciseFrames.has(s.id) || s.id.startsWith('__postext-ex')) sels.push(`div.pt-exercise.${cls}`);
    const sel = sels.join(', ');
    const under = (rest: string) => sels.map((x) => `${x} ${rest}`).join(', ');
    const bPx = px(s.body.fontSize);
    const pad = s.padding;
    const stripe = s.stripe.enabled && px(s.stripe.width) > 0 ? `${round(px(s.stripe.width) * (96 / dpi))}px solid ${s.stripe.color.hex}` : undefined;
    // `'right'` and `'end'` are the end of the box's lines, as the composed
    // page reads them.
    const side = s.stripe.side === 'top' ? 'border-block-start' : atLineEnd(s.stripe.side) ? 'border-inline-end' : 'border-inline-start';
    // A box's sides are the body flow's (#371): in a right-to-left book,
    // whose flow is mirrored, its left padding is on the page's right.
    const [padRight, padLeft] = rtl ? [pad.left, pad.right] : [pad.right, pad.left];
    // Corners of their own and a border per side (#1059); a joined tab
    // reflows as a plain tab.
    const radius = isCornerRadii(s.borderRadius)
      ? (() => {
          const r = s.borderRadius as Exclude<CornerRadius, Dimension>;
          const one = (d: Dimension | undefined) => (d ? em(d) : '0');
          // The corners of the body flow's sides, as the padding's.
          const [tl, tr, br, bl] = rtl ? [r.topRight, r.topLeft, r.bottomLeft, r.bottomRight] : [r.topLeft, r.topRight, r.bottomRight, r.bottomLeft];
          return [tl, tr, br, bl].some((d) => d && px(d) > 0)
            ? `border-radius: ${one(tl)} ${one(tr)} ${one(br)} ${one(bl)}`
            : undefined;
        })()
      : px(uniformRadius(s.borderRadius)!) > 0 && `border-radius: ${em(uniformRadius(s.borderRadius)!)}`;
    const sideBorders = s.border.sides
      ? (['top', 'right', 'bottom', 'left'] as const).map((k) => {
          const b = s.border.sides![rtl && k === 'left' ? 'right' : rtl && k === 'right' ? 'left' : k];
          return b.enabled && px(b.width) > 0 ? `border-${k}: ${round(px(b.width) * (96 / dpi))}px solid ${b.color.hex}` : `border-${k}: none`;
        })
      : [];
    const bodyGap = spacingEm(body.paragraphSpacing, body.lineHeight, bodyPx);
    const bgGrad = s.backgroundEnabled && s.backgroundGradient ? resolveGradientFill(s.backgroundGradient) : undefined;
    out.push(rule(sel, [
      s.backgroundEnabled && color(s.background, 'background-color'),
      bgGrad && `background-image: ${gradientCss(bgGrad)}`,
      s.backgroundEnabled && px(pad.bottom) === 0 && 'display: flow-root',
      !s.border.sides && s.border.enabled && px(s.border.width) > 0 && `border: ${round(px(s.border.width) * (96 / dpi))}px solid ${s.border.color.hex}`,
      ...sideBorders,
      stripe && `${side}: ${stripe}`,
      radius,
      v
        ? `padding: ${em(pad.left)} ${em(pad.top)} ${em(pad.right)} ${em(pad.bottom)}`
        : `padding: ${em(pad.top)} ${em(padRight)} ${em(pad.bottom)} ${em(padLeft)}`,
      bm(em(s.marginTop), em(s.marginBottom)),
      fam(s.body.fontFamily),
      `font-size: ${round(bPx / bodyPx)}em`,
      s.body.fontWeight !== body.fontWeight && `font-weight: ${s.body.fontWeight}`,
      color(s.body.color),
      s.body.italic && 'font-style: italic',
      s.body.smallCaps && 'font-variant: small-caps',
      s.body.letterSpacing && s.body.letterSpacing.value !== 0 && `letter-spacing: ${round(px(s.body.letterSpacing, bPx) / bPx)}em`,
      s.body.letterSpacing && s.body.letterSpacing.value !== 0 && TRACKED_LIGATURES,
      s.body.wordSpacing && s.body.wordSpacing.value !== 0 && `word-spacing: ${round(px(s.body.wordSpacing, bPx) / bPx)}em`,
      `text-align: ${ALIGN[s.body.textAlign] ?? 'start'}`,
    ]));
    // A hanging box (#1451): its paragraphs' turnovers padded in, the first
    // line taken back to the edge (or to the style's own first-line indent
    // beside a length); `true` hangs by the first-line indent.
    const hang = s.body.hangingIndent === true
      ? px(s.body.firstLineIndent, bPx)
      : typeof s.body.hangingIndent === 'object' ? px(s.body.hangingIndent, bPx) : 0;
    const first = hang > 0
      ? (typeof s.body.hangingIndent === 'object' && s.body.ownFirstLineIndent ? px(s.body.firstLineIndent, bPx) : 0) - hang
      : px(s.body.firstLineIndent, bPx);
    const calloutGap = spacingEm(s.body.paragraphSpacing, s.body.lineHeight, bPx);
    out.push(rule(under('p'), [
      hang > 0 ? `padding-inline-start: ${round(hang / bPx)}em` : bodyHang && 'padding-inline-start: 0',
      `text-indent: ${round(first / bPx)}em`,
      calloutGap > 0
        ? `margin-block-end: ${calloutGap}em`
        : bodyGap > 0 && 'margin-block-end: 0',
      lh(s.body.lineHeight, bPx),
    ]));
    if (hang === 0 && first > 0 && !body.indentFirstInBox) {
      out.push(rule(
        `${under('> p:first-child')}, ${under('> .pt-callout-title + p')}, ${under('> .pt-callout-icon + p')}`,
        ['text-indent: 0'],
      ));
    }
    const boldCol = s.body.boldColor ?? (s.body.color.hex !== body.color.hex ? s.body.color : undefined);
    const boldDecls = [
      boldCol && boldCol.hex !== body.boldColor?.hex && color(boldCol),
      s.body.boldFontWeight !== body.boldFontWeight && `font-weight: ${s.body.boldFontWeight}`,
    ];
    if (boldDecls.some(Boolean)) out.push(rule(`${under('strong')}, ${under('b')}`, boldDecls));
    const italicCol = s.body.italicColor ?? (s.body.color.hex !== body.color.hex ? s.body.color : undefined);
    if (italicCol && italicCol.hex !== body.italicColor?.hex) {
      out.push(rule(`${under('em')}, ${under('i')}`, [color(italicCol)]));
    }
    // Restore light heading colours inside dark-background callout boxes
    // where they remain legible (#2245, #2304, #2305).
    if (s.backgroundEnabled && (hexLuminance(s.background?.hex) ?? 1) < 0.45) {
      for (const level of config.headings.levels) {
        if (level.level >= 1 && level.level <= 6 && (hexLuminance(level.color?.hex) ?? 0) > headingMax) {
          out.push(rule(under(`h${level.level}`), [color(level.color)]));
        }
      }
      for (const hs of config.headingStyles) {
        const threshold = darkPage ? DARK_PAGE_INK_LUMINANCE : (hexLuminance(hs.palette.paper) ?? 1) < 0.45 ? LIGHT_INK_LUMINANCE : 0.85;
        if ((hexLuminance(hs.overrides.color?.hex) ?? 0) > threshold) {
          out.push(rule(under(`.${idOf('hs-', hs.id)}`), [color(hs.overrides.color)]));
        }
      }
    }
    const lbl = s.label;
    const t = s.titleStyle;
    const boxBgHex = s.backgroundEnabled ? s.background.hex : '#ffffff';
    const tabBg = lbl && (!lbl.joined || lbl.ownBackground) && lbl.background.hex !== boxBgHex
      ? lbl.background : undefined;
    // Honour callout label tab styling (font, ink, pill background) so tab
    // labels do not fall back to the default titleStyle colour (#2248).
    const useLabel = Boolean(lbl && (tabBg || (hexLuminance(lbl.color.hex) ?? 0) < 0.85 || (hexLuminance(boxBgHex) ?? 1) < 0.45));
    const tPx = px(useLabel ? lbl!.fontSize : t.fontSize);
    const tIndent = useLabel ? 0 : px(t.indent, tPx);
    const padX = tabBg ? px(lbl!.paddingX, tPx) : 0;
    const tabRadius = tabBg && lbl!.borderRadius ? (() => {
      const u = uniformRadius(lbl!.borderRadius);
      return u && px(u, tPx) > 0 ? `border-radius: ${round(px(u, tPx) / tPx)}em` : undefined;
    })() : undefined;
    out.push(rule(under('> .pt-callout-title'), [
      fam(useLabel ? lbl!.fontFamily : t.fontFamily),
      `font-size: ${round(tPx / bPx)}em`,
      `font-weight: ${useLabel ? lbl!.fontWeight : t.fontWeight}`,
      `font-style: ${!useLabel && t.italic ? 'italic' : 'normal'}`,
      color(useLabel ? lbl!.color : t.color),
      tabBg && 'display: inline-block',
      tabBg && color(tabBg, 'background-color'),
      tabBg && `padding: ${v ? `${padX > 0 ? round(padX / tPx) : 0.45}em 0.15em` : `0.15em ${padX > 0 ? round(padX / tPx) : 0.45}em`}`,
      tabRadius,
      !useLabel && t.lineHeight && lh(t.lineHeight, tPx),
      !useLabel && t.textTransform === 'uppercase' && 'text-transform: uppercase',
      !useLabel && t.letterSpacing.value !== 0 && `letter-spacing: ${round(px(t.letterSpacing, tPx) / tPx)}em`,
      !useLabel && t.letterSpacing.value !== 0 && TRACKED_LIGATURES,
      !useLabel && t.wordSpacing && t.wordSpacing.value !== 0 && `word-spacing: ${round(px(t.wordSpacing, tPx) / tPx)}em`,
      tIndent > 0 && `padding-inline-start: ${round(tIndent / tPx)}em`,
      `margin-block-end: ${round(px(t.gap, tPx) / tPx)}em`,
      s.body.textAlign !== 'left' && 'text-align: start',
      'text-indent: 0',
    ]));
    out.push(rule(under('li > .pt-lbl:first-child'), [color(s.lists.color)]));
    iconRules(s, sel, under, bPx, tPx);
  }

  /** The rules of a box style's icon (`.pt-callout-icon`, first in the
   *  box), placed as the composed page places it: centred over a side
   *  stripe, in a column of its own before the content (the box padded by
   *  the column), or as a badge hanging on a top corner (`position:
   *  'corner'`). A float whose margin box is zero wide, so the text keeps
   *  its measure; the box a formatting context of its own, so it holds an
   *  icon taller than its text. A vertical book places it with logical
   *  properties, along its lines: a reading system without logical floats
   *  sets it as a block before the title. */
  function iconRules(s: ResolvedConfig['calloutStyles'][number], sel: string, under: (rest: string) => string, bPx: number, tPx: number): void {
    const ic = s.icon;
    const on = ic.kind === 'glyph' ? ic.glyph.length > 0 : ic.kind === 'resource' ? ic.resourceId.length > 0 : ic.kind === 'shape';
    if (!on) return;
    const size = px(ic.size, bPx);
    const w = ic.width ? Math.max(size, px(ic.width, bPx)) : size;
    const vertical = options.vertical;
    // The box's sides in its flow, by the keys its padding and borders are
    // written with: a horizontal box puts `left` at the start of its lines
    // in either direction (#371); a vertical one sets them physically, its
    // lines running from its top, its blocks from its right.
    const key = vertical
      ? { start: 'top', end: 'bottom', head: 'right' } as const
      : { start: 'left', end: 'right', head: 'top' } as const;
    const stripeW = s.stripe.enabled ? px(s.stripe.width) : 0;
    const stripeEnd = atLineEnd(s.stripe.side);
    const sideStripe = stripeW > 0 && s.stripe.side !== 'top';
    const topStripe = stripeW > 0 && s.stripe.side === 'top';
    // The width of the border on one of the box's sides, by its key: none
    // where a stripe is drawn, which takes the border's place.
    const borderW = (k: 'top' | 'right' | 'bottom' | 'left') => {
      const b = s.border.sides?.[k] ?? s.border;
      return b.enabled ? px(b.width) : 0;
    };
    // The padding and the icon scale with the text (ems); the stripe and
    // the border are written in CSS px, so the icon is moved past them by
    // a relative offset in px (`shift`, `rise`) that leaves the layout as
    // it is.
    let end: boolean;
    let lead: number;
    let top = 0;
    let shift = 0;
    let rise = 0;
    const decls: (string | false | undefined)[] = [];
    if (ic.position === 'corner') {
      // Centred on the corner's border, flush with the box's top edge.
      end = atLineEnd(ic.cornerSide);
      const k = end ? key.end : key.start;
      lead = -(px(s.padding[k], bPx) + w / 2);
      shift = sideStripe && stripeEnd === end ? stripeW : borderW(k);
      top = -px(s.padding[key.head], bPx);
      rise = topStripe ? stripeW : borderW(key.head);
    } else if (sideStripe) {
      // Centred over the stripe.
      end = stripeEnd;
      lead = -(px(s.padding[end ? key.end : key.start], bPx) + w / 2);
      shift = stripeW / 2;
    } else {
      // A column of its own: the box's padding grows by it.
      end = false;
      const gap = px(s.titleStyle.gap, tPx);
      lead = -(w + gap);
      decls.push(`padding-${vertical ? 'inline-start' : rtl ? 'right' : 'left'}: ${round((px(s.padding[key.start], bPx) + w + gap) / bPx)}em`);
    }
    out.push(rule(sel, [...decls, 'display: flow-root']));
    // A glyph's lengths are in ems of its own size.
    const glyph = ic.kind === 'glyph';
    const base = glyph ? size : bPx;
    const e = (v: number) => `${round(v / base)}em`;
    // The properties placing it: physical in a horizontal book (read by
    // every reading system), logical in a vertical one.
    const side = vertical ? (end ? 'inline-end' : 'inline-start') : end !== rtl ? 'right' : 'left';
    const other = vertical ? (end ? 'inline-start' : 'inline-end') : end !== rtl ? 'left' : 'right';
    const inset = vertical ? `inset-${side}` : side;
    out.push(rule(under('> .pt-callout-icon'), [
      'display: block',
      `float: ${side}`,
      glyph && `font-size: ${round(size / bPx)}em`,
      `${vertical ? 'inline-size' : 'width'}: ${e(w)}`,
      `${vertical ? 'block-size' : 'height'}: ${e(size)}`,
      `margin-${side}: ${e(lead)}`,
      `margin-${other}: ${e(-w - lead)}`,
      top !== 0 && `margin-${vertical ? 'block-start' : 'top'}: ${e(top)}`,
      (shift > 0 || rise > 0) && 'position: relative',
      shift > 0 && `${inset}: ${round(-(shift * 96) / dpi)}px`,
      rise > 0 && `${vertical ? 'inset-block-start' : 'top'}: ${round(-(rise * 96) / dpi)}px`,
      'text-indent: 0',
      ...(glyph
        ? [fam(ic.fontFamily), `font-weight: ${ic.fontWeight}`, 'font-style: normal', 'line-height: 1', 'text-align: center', color(ic.color)]
        : []),
      ...(ic.kind === 'shape'
        ? ic.shape === 'dot'
          ? ['border-radius: 50%', color(ic.color, 'background-color')]
          : ['border-radius: 50%', 'box-sizing: border-box', `border: ${round(((ic.strokeWidth ? px(ic.strokeWidth, bPx) : size / 8) * 96) / dpi)}px solid ${ic.color.hex}`]
        : []),
    ]));
    if (ic.kind === 'resource') {
      out.push(rule(under('> .pt-callout-icon > img'), ['display: block', 'width: 100%', 'height: 100%', 'object-fit: contain']));
    }
  }

  // --- paragraph styles ----------------------------------------------------
  const bodyHyphens = body.hyphenation.enabled && (body.textAlign === 'justify' || body.hyphenation.ragged);
  const bodyParaGap = spacingEm(body.paragraphSpacing, body.lineHeight, bodyPx);
  const calloutParaPairs = new Set(options.calloutParaStyles ?? []);
  for (const s of config.paragraphStyles) {
    const sPx = px(s.fontSize);
    const cls = idOf('ps-', s.id);
    const styleHyphens = s.hyphenation && body.hyphenation.enabled && (s.textAlign === 'justify' || body.hyphenation.ragged);
    const mt = px(s.marginTop, sPx);
    const mb = px(s.marginBottom, sPx);
    const sb = px(s.spaceBetween, sPx);
    const pColor = legibleOnLight(s.color, [body.color, darkInk], paraMax) ?? s.color;
    out.push(rule(`p.${cls}, div.pt-verse.${cls}, div.pt-stanza.${cls}`, [
      fam(s.fontFamily),
      `font-size: ${round(sPx / bodyPx)}em`,
      lh(s.lineHeight, sPx),
      color(pColor),
      `text-align: ${ALIGN[s.textAlign] ?? 'start'}`,
      s.fontWeight !== body.fontWeight && `font-weight: ${s.fontWeight}`,
      s.italic && 'font-style: italic',
      s.smallCaps && 'font-variant: small-caps',
      (!s.hyphenation || (bodyHyphens && !styleHyphens)) && 'hyphens: manual',
      styleHyphens && !bodyHyphens && 'hyphens: auto',
      styleHyphens && !bodyHyphens && '-epub-hyphens: auto',
      styleHyphens && !bodyHyphens && '-webkit-hyphens: auto',
      s.textTransform === 'uppercase' && 'text-transform: uppercase',
      // The style's own tracking (#907), in its own ems.
      s.letterSpacing && s.letterSpacing.value !== 0 && `letter-spacing: ${round(px(s.letterSpacing, sPx) / sPx)}em`,
      s.letterSpacing && s.letterSpacing.value !== 0 && TRACKED_LIGATURES,
      s.wordSpacing && s.wordSpacing.value !== 0 && `word-spacing: ${round(px(s.wordSpacing, sPx) / sPx)}em`,
      // The style's own line breaking between CJK characters (#463).
      s.wordBreak && `word-break: ${s.wordBreak}`,
      px(s.indent, sPx) > 0 && `margin-inline-start: ${round(px(s.indent, sPx) / sPx)}em`,
      // 地からN字上げ (#424).
      s.endIndent && px(s.endIndent, sPx) > 0 && `margin-inline-end: ${round(px(s.endIndent, sPx) / sPx)}em`,
      `text-indent: ${round(px(s.firstLineIndent, sPx) / sPx)}em`,
      mt > 0 && `margin-block-start: ${round(mt / sPx)}em`,
      mb > 0 ? `margin-block-end: ${round(mb / sPx)}em` : bodyParaGap > 0 && 'margin-block-end: 0',
    ]));
    // Consecutive paragraphs of the same style take `spaceBetween` rather than
    // repeating the group's `marginTop` (#2093).
    if (sb !== mt && (mt > 0 || sb > 0)) {
      out.push(rule(`p.${cls} + p.${cls}`, [`margin-block-start: ${round(sb / sPx)}em`]));
    }
    // Non-tail paragraphs of a `:::paragraphs` group take `spaceBetween` rather
    // than repeating the group's `marginBottom` (#2100).
    if (sb !== mb && (mb > 0 || sb > 0)) {
      out.push(rule(`p.${cls}.pt-ps-mid`, [`margin-block-end: ${round(sb / sPx)}em`]));
    }
    // A hanging indent: the paragraph's turnovers padded in, its first line
    // taken back to its own indent (the style's, when it sets one, #620).
    // A poem's lines hang on their own (`.pt-verse-line`).
    const hang = px(s.hangingIndent, sPx);
    if (hang > 0) {
      const first = s.ownFirstLineIndent ? px(s.firstLineIndent, sPx) : 0;
      out.push(rule(`p.${cls}`, [`padding-inline-start: ${round(hang / sPx)}em`, `text-indent: ${round((first - hang) / sPx)}em`]));
    } else if (bodyHang) {
      out.push(rule(`p.${cls}`, ['padding-inline-start: 0']));
    }
    // Bold and italic colours/weights declared on a paragraph style (#2101, #2304).
    const rawBold = s.boldColor ?? (s.color.hex !== body.color.hex ? s.color : undefined);
    const pBoldCol = legibleOnLight(rawBold, [body.boldColor, body.color, darkInk], paraMax);
    const pBoldDecls = [
      pBoldCol && pBoldCol.hex !== body.boldColor?.hex && color(pBoldCol),
      s.boldFontWeight !== body.boldFontWeight && `font-weight: ${s.boldFontWeight}`,
    ];
    if (pBoldDecls.some(Boolean)) {
      out.push(rule(`p.${cls} strong, p.${cls} b, aside.pt-callout p.${cls} strong, aside.pt-callout p.${cls} b`, pBoldDecls));
    }
    const rawItalic = s.italicColor ?? (s.color.hex !== body.color.hex ? s.color : undefined);
    const pItalicCol = legibleOnLight(rawItalic, [body.italicColor, body.color, darkInk], paraMax);
    if (pItalicCol && pItalicCol.hex !== body.italicColor?.hex) {
      out.push(rule(`p.${cls} em, p.${cls} i, aside.pt-callout p.${cls} em, aside.pt-callout p.${cls} i`, [color(pItalicCol)]));
    }
    // Paragraph styles placed inside callouts (#2101, #2267): beat `aside.pt-callout-<c> p`
    // specificity (0,1,2) so the paragraph style's own font size (avoiding double `em`
    // scaling), leading, indents and bottom margin apply — while fields in `inheritsBody`
    // inherit the enclosing callout's body typography instead of the document's.
    const inh = body.paragraphStylesInBoxes === 'document' ? undefined : new Set(s.inheritsBody);
    for (const c of config.calloutStyles) {
      if (!calloutParaPairs.has(`${c.id}\u0000${s.id}`)) continue;
      const cCls = idOf('pt-callout-', c.id);
      const cPx = px(c.body.fontSize);
      const effPx = inh?.has('fontSize') ? cPx : sPx;
      const effLh = inh?.has('lineHeight') ? c.body.lineHeight : s.lineHeight;
      const cHang = c.body.hangingIndent === true
        ? px(c.body.firstLineIndent, cPx)
        : typeof c.body.hangingIndent === 'object' ? px(c.body.hangingIndent, cPx) : 0;
      const effHang = px(s.hangingIndent, effPx);
      const pFirst = effHang > 0
        ? (s.ownFirstLineIndent ? px(s.firstLineIndent, effPx) : 0) - effHang
        : px(s.firstLineIndent, effPx);
      const effMb = px(s.marginBottom, effPx);
      const effSb = px(s.spaceBetween, effPx);
      const exFrame = exerciseFrames.has(c.id) || c.id.startsWith('__postext-ex');
      const pSel = exFrame ? `aside.${cCls} p.${cls}, div.pt-exercise.${cCls} p.${cls}` : `aside.${cCls} p.${cls}`;
      const midSel = exFrame ? `aside.${cCls} p.${cls}.pt-ps-mid, div.pt-exercise.${cCls} p.${cls}.pt-ps-mid` : `aside.${cCls} p.${cls}.pt-ps-mid`;
      const darkBox = c.backgroundEnabled && (hexLuminance(c.background?.hex) ?? 1) < 0.45;
      const restoreLight = darkBox && !inh?.has('color') && (hexLuminance(s.color.hex) ?? 0) > paraMax;
      out.push(rule(pSel, [
        inh?.has('fontFamily') && c.body.fontFamily !== s.fontFamily && fam(c.body.fontFamily),
        inh?.has('color') && c.body.color.hex !== s.color.hex && color(c.body.color),
        restoreLight && color(s.color),
        inh?.has('fontWeight') && c.body.fontWeight !== s.fontWeight && `font-weight: ${c.body.fontWeight}`,
        cPx !== bodyPx && (inh?.has('fontSize') ? 'font-size: 1em' : `font-size: ${round(sPx / cPx)}em`),
        lh(effLh, effPx),
        effHang > 0 ? `padding-inline-start: ${round(effHang / effPx)}em` : (cHang > 0 || bodyHang) && 'padding-inline-start: 0',
        `text-indent: ${round(pFirst / effPx)}em`,
        `margin-block-end: ${effMb > 0 ? `${round(effMb / effPx)}em` : '0'}`,
      ]));
      const vDecls = [
        inh?.has('fontFamily') && c.body.fontFamily !== s.fontFamily && fam(c.body.fontFamily),
        inh?.has('color') && c.body.color.hex !== s.color.hex && color(c.body.color),
        restoreLight && color(s.color),
        inh?.has('fontWeight') && c.body.fontWeight !== s.fontWeight && `font-weight: ${c.body.fontWeight}`,
        cPx !== bodyPx && (inh?.has('fontSize') ? 'font-size: 1em' : `font-size: ${round(sPx / cPx)}em`),
        lh(effLh, effPx),
      ];
      const vSel = exFrame
        ? `aside.${cCls} div.pt-verse.${cls}, aside.${cCls} div.pt-stanza.${cls}, div.pt-exercise.${cCls} div.pt-verse.${cls}, div.pt-exercise.${cCls} div.pt-stanza.${cls}`
        : `aside.${cCls} div.pt-verse.${cls}, aside.${cCls} div.pt-stanza.${cls}`;
      if (vDecls.some(Boolean)) out.push(rule(vSel, vDecls));
      if (effSb !== effMb && (effMb > 0 || effSb > 0)) {
        out.push(rule(midSel, [`margin-block-end: ${round(effSb / effPx)}em`]));
      }
    }
  }
  return {
  };
}
