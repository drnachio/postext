// The book stylesheet's rules for the body text, the headings, quotations and
// lists (#1276: split out of css.ts).
import { rule, ALIGN, japaneseDecls, TRACKED_LIGATURES, hexLuminance, legibleOnLight, LIGHT_INK_LUMINANCE, DARK_PAGE_INK_LUMINANCE, darkPageFallback } from './helpers.js';
import { round, idOf } from '../inline.js';
import { dimensionToPx, linkStyleFor, type ResolvedConfig, type Dimension, type ColorValue, type ResolvedBodyTextConfig } from 'postext';
import type { StylesheetOptions, CssRule } from './types.js';

/** What createTextRules takes from bookStylesheet. */
export interface TextRulesDeps {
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
  out: (string | CssRule)[];
}

export function createTextRules(deps: TextRulesDeps) {
  const {
    config, options, dpi, body, bodyPx, fam, em, lh, color, px, spacingEm, out
  } = deps;
  // --- body text -----------------------------------------------------------
  const hyphens = body.hyphenation.enabled && (body.textAlign === 'justify' || body.hyphenation.ragged);
  const v = Boolean(options.vertical);
  const bm = (start: string, end?: string) => (v
    ? (end === undefined || end === start ? `margin: 0 ${start}` : `margin: 0 ${start} 0 ${end}`)
    : (end === undefined ? `margin: ${start} 0` : `margin: ${start} 0 ${end}`));
  if (v) {
    out.push(rule('html', ['writing-mode: vertical-rl', '-epub-writing-mode: vertical-rl', '-webkit-writing-mode: vertical-rl']));
    out.push(rule('html.pt-cover', ['writing-mode: horizontal-tb', '-epub-writing-mode: horizontal-tb', '-webkit-writing-mode: horizontal-tb']));
  }
  const { darkPage, ink: darkInk } = darkPageFallback(config.page.backgroundColor);
  const inkMax = darkPage ? DARK_PAGE_INK_LUMINANCE : 0.85;
  const bodyInk = legibleOnLight(body.color, [darkInk], inkMax) ?? body.color;
  const boldInk = legibleOnLight(body.boldColor, [bodyInk, darkInk], inkMax);
  const italicInk = legibleOnLight(body.italicColor, [bodyInk, darkInk], inkMax);
  const refInk = legibleOnLight(body.referenceColor, [boldInk, bodyInk, darkInk], inkMax);
  out.push(rule('body', [
    fam(body.fontFamily),
    lh(body.lineHeight, bodyPx),
    color(bodyInk),
    `text-align: ${ALIGN[body.textAlign] ?? 'start'}`,
    hyphens && 'hyphens: auto',
    hyphens && '-epub-hyphens: auto',
    hyphens && '-webkit-hyphens: auto',
    body.fontWeight !== 400 && `font-weight: ${body.fontWeight}`,
    // CSS names the two rules the other way round (#717): `orphans` is
    // the lines a paragraph keeps at the foot of a page (the engine's
    // `avoidWidows`), `widows` the lines at the head of the next (its
    // `avoidOrphans`). A rule that is off writes 1: the initial value of
    // both properties is 2, so leaving one out would keep the rule.
    `orphans: ${body.avoidWidows ? Math.max(1, body.widowMinLines) : 1}`,
    `widows: ${body.avoidOrphans ? Math.max(1, body.orphanMinLines) : 1}`,
    'margin: 0',
    v ? 'padding: 1em 0' : 'padding: 0 1em',
    body.wordSpacing && body.wordSpacing.value !== 0 && `word-spacing: ${round(px(body.wordSpacing, bodyPx) / bodyPx)}em`,
    ...japaneseDecls(config.cjk),
  ]));
  out.push(rule('body.pt-cover', ['margin: 0', 'padding: 0', 'text-align: center']));
  out.push(rule('body.pt-cover img', ['display: block', 'max-width: 100%', 'max-height: 100vh', 'width: auto', 'height: auto', 'margin: 0 auto']));
  const indent = px(body.firstLineIndent);
  const bodyHang = body.hangingIndent && indent > 0 ? indent : 0;
  const ratio = round(dimensionToPx(body.lineHeight, dpi, bodyPx) / bodyPx);
  const spacing = spacingEm(body.paragraphSpacing, body.lineHeight);
  out.push(rule('p', [
    'margin: 0',
    bodyHang > 0 && `padding-inline-start: ${round(bodyHang / bodyPx)}em`,
    bodyHang > 0
      ? `text-indent: -${round(bodyHang / bodyPx)}em`
      : spacing === 0 && indent > 0 && `text-indent: ${round(indent / bodyPx)}em`,
    spacing > 0 && `margin-block-end: ${spacing}em`,
  ]));
  if (bodyHang === 0 && spacing === 0 && indent > 0) {
    // The first paragraph after a heading, a list, a figure… is not
    // indented (unless the book indents after headings). In CJK prose
    // (clreq §7.2, JLReq §3.1.5) `indentAfterHeading: true` indents every
    // paragraph, including those after side callouts or figures (#2127).
    const cjkAllIndent = body.indentAfterHeading && /^(zh|ja|ko)\b/i.test(config.locale ?? '');
    if (!cjkAllIndent) {
      const after = ['ul', 'ol', 'blockquote', 'figure', 'div', 'aside', 'nav', 'section > p:first-child'];
      if (!body.indentAfterHeading) after.unshift('h1', 'h2', 'h3', 'h4', 'h5', 'h6', 'p.pt-heading-meta');
      out.push(rule(after.map((s) => (s.includes(' ') ? s : `${s} + p`)).join(', '), ['text-indent: 0']));
    }
  }
  out.push(rule('strong, b', [`font-weight: ${body.boldFontWeight}`, color(boldInk)]));
  out.push(rule('em, i', body.emphasis === 'bold'
    ? ['font-style: normal', `font-weight: ${body.boldFontWeight}`, color(boldInk)]
    : body.emphasis === 'overline'
      ? ['font-style: normal', 'text-decoration: overline', color(italicInk)]
      : body.emphasis === 'color'
        ? ['font-style: normal', color(italicInk)]
        : [color(italicInk)]));
  // Match Canvas/PDF/HTML: bold colour takes precedence over italic colour (#2370).
  out.push(rule('strong em, strong i, b em, b i', ['color: inherit']));
  // A book that styles its links here (#1402) sets their colour and line;
  // one that does not underlines them in the text's colour.
  const link = linkStyleFor(config.links, options.linkOutput ?? 'epub');
  out.push(rule('a', link
    ? [
      link.color ? color(link.color) : 'color: inherit',
      link.underline === 'none' ? 'text-decoration: none' : `text-decoration: underline ${link.underline}${link.underlineColor ? ` ${link.underlineColor.hex}` : ''}`,
      link.underline !== 'none' && 'text-decoration-thickness: 0.06em',
      link.underline !== 'none' && 'text-underline-offset: 0.13em',
    ]
    : ['color: inherit', 'text-decoration: underline']));
  out.push(rule('a.pt-ref', [
    color(refInk),
    'text-decoration: none',
    body.referenceBold && `font-weight: ${body.boldFontWeight}`,
    body.referenceItalic && 'font-style: italic',
  ]));
  out.push(rule('a.pt-ref strong, a.pt-ref b, a.pt-ref em, a.pt-ref i', ['color: inherit']));
  out.push(rule('a.pt-cite', [
    'color: inherit',
    'text-decoration: none',
    !config.citations.hyphenateNames && 'hyphens: none',
    !config.citations.hyphenateNames && '-epub-hyphens: none',
    !config.citations.hyphenateNames && '-webkit-hyphens: none',
  ]));
  // Glossary uses link silently in prose ink like citations (#2370).
  out.push(rule('a.pt-gls-ref', ['color: inherit', 'text-decoration: none']));
  out.push(rule('a.pt-pageref', ['text-decoration: none']));
  out.push(rule('sup, sub', ['line-height: 0', 'font-size: 0.7em']));

  // --- headings ------------------------------------------------------------
  const headings = config.headings;
  /** The body's line pitch, px: a 行取り heading (`lineSpan`, #424) takes
   *  whole numbers of it. */
  const bodyLinePx = body.lineHeight.unit === 'em' || body.lineHeight.unit === 'rem'
    ? body.lineHeight.value * bodyPx
    : px(body.lineHeight);
  for (const level of headings.levels) {
    if (level.level < 1 || level.level > 6) continue;
    const hPx = px(level.fontSize);
    // 行取り: the heading's line centred in N body lines, its margins the
    // rest of them (a reflowable book has no grid to keep).
    const lineSpanMargin = level.lineSpan !== undefined
      ? Math.max(0, (level.lineSpan * bodyLinePx - (level.lineHeight.unit === 'em' || level.lineHeight.unit === 'rem' ? level.lineHeight.value * hPx : px(level.lineHeight, hPx))) / 2)
      : undefined;
    // Reflowable EPUB drops print advancedDesign openers; when print zeroed a
    // heading margin because the opener band supplied that space, restore default
    // heading breathing room so headings and opening text don't collide (#2098, #2124).
    const mt = px(level.marginTop, hPx);
    const mb = px(level.marginBottom, hPx);
    const adv = Boolean(level.advancedDesign?.enabled);
    const topM = adv && mt === 0 ? '1.5em' : `${round(mt / hPx)}em`;
    const botM = adv && mb === 0 ? '0.5em' : `${round(mb / hPx)}em`;
    // Reflowable EPUB drops print page decorations (title tabs, dark opener
    // bands): a near-white heading colour meant for a dark print tab would
    // become invisible on white pages and part openers (#2245). Fall back to a
    // legible dark ink on bare pages; dark-background callouts restore the
    // light heading colour in boxes.ts.
    const headingColor = legibleOnLight(level.color, [headings.color, body.color, darkInk], inkMax);
    const levelDecls = [
      fam(level.fontFamily || headings.fontFamily),
      `font-size: ${round(hPx / bodyPx)}em`,
      lh(level.lineHeight, hPx),
      `font-weight: ${level.fontWeight}`,
      `font-style: ${level.italic ? 'italic' : 'normal'}`,
      color(headingColor),
      `text-align: ${ALIGN[headings.textAlign] ?? 'start'}`,
      level.letterSpacing.value !== 0 && `letter-spacing: ${em(level.letterSpacing, hPx)}`,
      level.letterSpacing.value !== 0 && TRACKED_LIGATURES,
      level.wordSpacing && level.wordSpacing.value !== 0 && `word-spacing: ${em(level.wordSpacing, hPx)}`,
      level.textTransform === 'uppercase' && 'text-transform: uppercase',
      lineSpanMargin !== undefined ? bm(`${round(lineSpanMargin / hPx)}em`) : bm(topM, botM),
      // 字下げ: the indent counts body characters.
      level.indent && px(level.indent) > 0 && `margin-inline-start: ${round(px(level.indent) / hPx)}em`,
      // Heading first-line indent (e.g. GB/T 9704 空二字，回行顶格, #2132) counts body ems.
      level.firstLineIndent && px(level.firstLineIndent) > 0 && `text-indent: ${round(px(level.firstLineIndent) / hPx)}em`,
      'hyphens: manual',
      '-epub-hyphens: manual',
      'page-break-after: avoid',
      'break-after: avoid',
    ];
    out.push(rule(`h${level.level}`, levelDecls));
    if (options.clampedHeadings?.includes(level.level)) {
      // Preserve the author's level typography when the element tag was clamped (#2083).
      out.push(rule(`.pt-hl-${level.level}`, [
        ...levelDecls,
        level.letterSpacing.value === 0 && 'letter-spacing: normal',
        (!level.wordSpacing || level.wordSpacing.value === 0) && 'word-spacing: normal',
        level.textTransform !== 'uppercase' && 'text-transform: none',
      ]));
    }
  }
  const zeroedLevelMargins = headings.levels.some((l) => !l.advancedDesign?.enabled && (px(l.marginTop, px(l.fontSize)) === 0 || px(l.marginBottom, px(l.fontSize)) === 0));
  for (const style of config.headingStyles) {
    const o = style.overrides;
    const sPx = o.fontSize ? px(o.fontSize) : undefined;
    const adv = Boolean(o.advancedDesign?.enabled);
    const mt = o.marginTop !== undefined ? px(o.marginTop, sPx ?? bodyPx) : undefined;
    const mb = o.marginBottom !== undefined ? px(o.marginBottom, sPx ?? bodyPx) : undefined;
    const restoreMargins = adv && ((mt === undefined && mb === undefined && zeroedLevelMargins) || mt === 0 || mb === 0);
    out.push(rule(`.${idOf('hs-', style.id)}`, [
      o.fontFamily && fam(o.fontFamily),
      sPx !== undefined && `font-size: ${round(sPx / bodyPx)}em`,
      o.fontWeight !== undefined && `font-weight: ${o.fontWeight}`,
      o.italic !== undefined && `font-style: ${o.italic ? 'italic' : 'normal'}`,
      o.color && color(legibleOnLight(
        o.color,
        [headings.color, body.color, darkInk],
        darkPage ? DARK_PAGE_INK_LUMINANCE : (hexLuminance(style.palette.paper) ?? 1) < 0.45 ? LIGHT_INK_LUMINANCE : 0.85,
      )),
      o.textTransform && `text-transform: ${o.textTransform === 'uppercase' ? 'uppercase' : 'none'}`,
      restoreMargins && bm('1.5em', '0.5em'),
      'indent' in o && `margin-inline-start: ${o.indent ? `${round(px(o.indent) / (sPx ?? bodyPx))}${sPx !== undefined ? 'em' : 'rem'}` : '0'}`,
      'firstLineIndent' in o && `text-indent: ${o.firstLineIndent ? `${round(px(o.firstLineIndent) / (sPx ?? bodyPx))}${sPx !== undefined ? 'em' : 'rem'}` : '0'}`,
    ]));
  }
  out.push(rule('.pt-part-title', ['text-align: center', 'margin-block-start: 3em']));
  out.push(rule('.pt-part-number', ['display: block', 'font-size: 0.6em', 'margin-block-end: 0.5em']));
  out.push(rule('p.pt-heading-meta', [
    'font-size: 0.9em',
    bm('0.15em', '0.6em'),
    'text-indent: 0',
    bodyHang > 0 && 'padding-inline-start: 0',
    headings.textAlign !== 'left' && `text-align: ${ALIGN[headings.textAlign] ?? 'start'}`,
    'page-break-after: avoid',
    'break-after: avoid',
  ]));
  out.push(rule('.pt-hidden', [
    'position: absolute',
    'width: 1px',
    'height: 1px',
    'overflow: hidden',
    'clip: rect(0 0 0 0)',
    'white-space: nowrap',
  ]));

  // --- quotations, lists ---------------------------------------------------
  const bq = body.blockquote;
  out.push(rule('blockquote', [
    bm(`${ratio / 2}em`),
    `margin-inline-start: ${em(bq.indent)}`,
    color(bq.color),
    bq.italic && 'font-style: italic',
  ]));
  if (bq.firstLineIndent !== undefined) {
    const bqIndentPx = px(bq.firstLineIndent);
    const bqEm = bqIndentPx === 0 ? '0' : `${round(bqIndentPx / bodyPx)}em`;
    out.push(rule('blockquote p', bodyHang > 0
      ? [`padding-inline-start: ${bqEm}`, `text-indent: ${bqIndentPx === 0 ? '0' : `-${bqEm}`}`]
      : [`text-indent: ${bqEm}`]));
  }
  if (bq.italic) out.push(rule('blockquote em', ['font-style: normal']));
  const ul = config.unorderedLists;
  const ol = config.orderedLists;
  const sameListMargin = em(ul.marginTop) === em(ol.marginTop) && em(ul.marginBottom) === em(ol.marginBottom);
  out.push(rule('ul, ol', [
    'list-style: none',
    sameListMargin && bm(em(ol.marginTop), em(ol.marginBottom)),
    'padding-inline-start: 1.6em',
    'text-indent: 0',
  ]));
  if (!sameListMargin) {
    out.push(rule('ul', [bm(em(ul.marginTop), em(ul.marginBottom))]));
    out.push(rule('ol', [bm(em(ol.marginTop), em(ol.marginBottom))]));
  }
  const sameItemGap = em(ul.itemSpacing) === em(ol.itemSpacing);
  if (sameItemGap) {
    out.push(rule('li', ['display: flow-root', ol.itemSpacing.value > 0 && `margin-block-start: ${em(ol.itemSpacing)}`]));
  } else {
    out.push(rule('li', ['display: flow-root']));
    out.push(rule('ul > li', [ul.itemSpacing.value > 0 && `margin-block-start: ${em(ul.itemSpacing)}`]));
    out.push(rule('ol > li', [ol.itemSpacing.value > 0 && `margin-block-start: ${em(ol.itemSpacing)}`]));
  }
  out.push(rule('li li', ['margin-block-start: 0']));
  // Float hanging markers out of the line box so justified list items do not
  // stretch the space after `.pt-lbl` and line 1 aligns with wrapped lines (#2372).
  out.push(rule('li > .pt-lbl:first-child', [
    'float: left',
    'min-width: 1.6em',
    'margin-inline-start: -1.6em',
    'padding-inline-end: 0.35em',
    'box-sizing: border-box',
    'text-indent: 0',
  ]));
  out.push(rule('[dir="rtl"] li > .pt-lbl:first-child, li[dir="rtl"] > .pt-lbl:first-child', ['float: right']));
  out.push(rule('ul > li > .pt-lbl:first-child', [ul.fontFamily !== body.fontFamily && fam(ul.fontFamily), color(legibleOnLight(ul.color, [bodyInk, darkInk], inkMax)), ul.fontWeight !== body.fontWeight && `font-weight: ${ul.fontWeight}`]));
  out.push(rule('ol > li > .pt-lbl:first-child', [ol.fontFamily !== body.fontFamily && fam(ol.fontFamily), color(legibleOnLight(ol.color, [bodyInk, darkInk], inkMax)), ol.fontWeight !== body.fontWeight && `font-weight: ${ol.fontWeight}`]));
  out.push(rule('.pt-done', ['text-decoration: line-through']));
  if (options.spaceTiers?.length) {
    for (const tier of options.spaceTiers) {
      out.push(rule(`.pt-chapter .pt-space-${tier}`, [`margin-block-start: ${round(tier * ratio)}rem`]));
    }
  }
  if (options.pageBreaks) {
    out.push(rule('.pt-chapter .pt-break-before', [
      'page-break-before: always',
      'break-before: page',
      `margin-block-start: ${round(Math.max(2, 2 * ratio))}rem`,
    ]));
  }
  return {
  };
}
