// The book stylesheet's rules for classical verse, stanzas, line numbers,
// tab stops, code listings, drop caps and text wrap (#1276: split out of
// css.ts).
import { rule, legibleOnLight, darkPageFallback, LIGHT_INK_LUMINANCE, DARK_PAGE_INK_LUMINANCE } from './helpers.js';
import { resolvedCodeStyle, dimensionToPx, gradientCss, isGradientFill, paintFillFallbackColor, resolveGradientFill, type Dimension, type ResolvedConfig, type ColorValue, type ResolvedBodyTextConfig } from 'postext';
import { round } from '../inline.js';
import type { StylesheetOptions, CssRule } from './types.js';

/** What createVerseRules takes from bookStylesheet. */
export interface VerseRulesDeps {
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
  out: (string | CssRule)[];
}

export function createVerseRules(deps: VerseRulesDeps) {
  const {
    config, options, dpi, body, bodyPx, fam, em, lh, color, px, out
  } = deps;
  // --- classical verse -----------------------------------------------------
  // A bayt is a row of two equal hemistich columns (and the ornament's,
  // empty without one): the ṣadr from the start side, the ʿajuz flush
  // with the end side, so the rhymes stand in one column as in print. On
  // a narrow screen the two halves stagger, the ʿajuz on its own line
  // flush with the end, as the print does when they do not fit.
  // A stanza set line by line (#620): its lines of verse, a blank line
  // between stanzas, never hyphenated; each line's hang is on its own
  // element.
  if (options.stanzas) {
    out.push(rule('.pt-stanza', ['margin: 0 0 1em', 'text-indent: 0', 'text-align: start', 'hyphens: manual']));
    out.push(rule('aside.pt-callout > .pt-stanza:last-child', ['margin-bottom: 0']));
    out.push(rule('.pt-verse-line', ['display: block']));
  }
  // Line numbers (#621, #2323): a poem's every Nth line carries its number in a
  // margin on the start side of numbered stanzas only, out of the reading order.
  if (options.stanzas && options.lineNumbers) {
    const ln = config.lineNumbers;
    const lnPx = ln ? px(ln.fontSize) : bodyPx * 0.8;
    const { darkPage, ink: darkInk } = darkPageFallback(config.page.backgroundColor);
    const lnColor = ln ? (legibleOnLight(ln.color, [body.color, darkInk], darkPage ? DARK_PAGE_INK_LUMINANCE : LIGHT_INK_LUMINANCE) ?? ln.color) : undefined;
    out.push(rule('.pt-stanza-numbered', ['padding-left: 3em']));
    out.push(rule('.pt-verse-line', ['position: relative']));
    out.push(rule('.pt-line-number', [
      'position: absolute', 'right: 100%', 'margin-right: 0.8em', 'text-indent: 0',
      ln && ln.fontFamily !== body.fontFamily && fam(ln.fontFamily),
      `font-size: ${round(lnPx / bodyPx)}em`,
      ln && ln.fontWeight !== body.fontWeight && `font-weight: ${ln.fontWeight}`,
      ln?.italic && 'font-style: italic',
      lnColor && lnColor.hex !== body.color.hex && color(lnColor),
      'white-space: nowrap', '-webkit-user-select: none', 'user-select: none',
    ]));
    out.push(rule('[dir="rtl"] .pt-stanza-numbered, .pt-stanza-numbered[dir="rtl"]', ['padding-left: 0', 'padding-right: 3em']));
    out.push(rule('[dir="rtl"] .pt-line-number, .pt-stanza[dir="rtl"] .pt-line-number', ['right: auto', 'left: 100%', 'margin-right: 0', 'margin-left: 0.8em']));
  }
  // Tab stops (#622): a line holding tabs is a row of its parts; a filler
  // (with its leader as a border on the baseline) pushes the part after it
  // to the row's end, a start stop's part keeps its printed width.
  if (options.tabs) {
    out.push(rule('.pt-tab-row', ['display: flex', 'align-items: baseline', 'align-items: last baseline', 'text-indent: 0']));
    out.push(rule('.pt-tab-row.pt-tab-cols', ['align-items: baseline']));
    out.push(rule('.pt-tab-part', ['flex: 0 1 auto']));
    out.push(rule('.pt-tab-fill + .pt-tab-part', ['flex-shrink: 0']));
    out.push(rule('.pt-tab-end', ['flex-shrink: 0', 'text-align: end']));
    out.push(rule('.pt-tab-rest', ['flex: 1 1 0', 'min-width: 0']));
    out.push(rule('.pt-tab-fill', ['flex: 1 1 auto', 'min-width: 1em', 'margin: 0 0.5em']));
    out.push(rule('.pt-tab-gap', ['flex: 0 0 0.5em']));
    out.push(rule('li.pt-li-tab', ['position: relative']));
    out.push(rule('li.pt-li-tab > .pt-lbl:first-child', ['position: absolute', 'inset-inline-start: 0', 'top: 0']));
    out.push(rule('.pt-leader-dots', ['border-bottom: 0.12em dotted currentColor']));
    out.push(rule('.pt-leader-rule', ['border-bottom: 0.06em solid currentColor']));
  }
  // Code listings (#624): the box of `codeStyle` around `<pre><code>`, the
  // lines as written in the code face, turned over by the reading system
  // when the screen is narrow (`pre-wrap`); numbers and wrap left out of a
  // selection; the highlighted lines tinted.
  if (options.code) {
    const cs = resolvedCodeStyle(config);
    const codePx = dimensionToPx(cs.fontSize, dpi, bodyPx);
    const bodyLead = body.lineHeight.unit === 'em' || body.lineHeight.unit === 'rem' ? body.lineHeight.value * bodyPx : px(body.lineHeight);
    const codeLead = cs.lineHeight ? lh(cs.lineHeight, codePx) : `line-height: ${round(bodyLead / codePx)}`;
    const len = (d: Dimension) => em(d, codePx);
    out.push(rule('.pt-code-box', [
      'display: block',
      `margin: ${em(cs.marginTop, codePx)} 0 ${em(cs.marginBottom, codePx)}`,
      `font-size: ${round(codePx / bodyPx)}em`,
      cs.backgroundEnabled && color(cs.background, 'background-color'),
      cs.border.enabled && `border: ${round(px(cs.border.width) / codePx)}em solid ${cs.border.color.hex}`,
      px(cs.borderRadius, codePx) > 0 && `border-radius: ${len(cs.borderRadius)}`,
      `padding: ${len(cs.padding.top)} ${len(cs.padding.right)} ${len(cs.padding.bottom)} ${len(cs.padding.left)}`,
      'text-indent: 0',
    ]));
    const titleFace = cs.titleStyle?.fontFamily ?? cs.label?.fontFamily ?? cs.fontFamily;
    const titleColor = cs.titleStyle?.color ?? cs.label?.color ?? cs.color;
    const rawTitleBg = cs.label?.background;
    const titleBgColor = rawTitleBg ? paintFillFallbackColor(rawTitleBg, cs.background) : undefined;
    const titleBgGrad = rawTitleBg && isGradientFill(rawTitleBg) ? resolveGradientFill(rawTitleBg) : undefined;
    const titleBg = !cs.titleStyle && titleBgColor && (titleBgGrad || titleBgColor.hex !== cs.background.hex)
      ? titleBgColor : undefined;
    out.push(rule('.pt-code-title', [
      fam(titleFace),
      cs.titleStyle?.fontSize && `font-size: ${round(dimensionToPx(cs.titleStyle.fontSize, dpi, codePx) / codePx)}em`,
      `font-weight: ${cs.titleStyle?.fontWeight ?? 'bold'}`,
      color(titleColor),
      titleBg && 'display: inline-block',
      titleBg && color(titleBg, 'background-color'),
      titleBg && titleBgGrad && `background-image: ${gradientCss(titleBgGrad)}`,
      titleBg && 'padding: 0.1em 0.45em',
      'margin: 0 0 0.4em',
      'text-indent: 0',
    ]));
    out.push(rule('pre.pt-code', [
      fam(cs.fontFamily), 'font-size: 1em', codeLead, 'margin: 0', color(cs.color),
      'white-space: pre-wrap', 'overflow-wrap: anywhere', `tab-size: ${cs.tabSize}`, `-moz-tab-size: ${cs.tabSize}`,
      'text-align: left', 'hyphens: none',
    ]));
    out.push(rule('pre.pt-code code', ['font: inherit', 'background: none']));
    out.push(rule('.pt-code-num', [color(cs.lineNumberColor), 'margin-right: 1em', '-webkit-user-select: none', 'user-select: none']));
    out.push(rule('mark.pt-code-hl', [color(cs.highlightBackground, 'background-color'), 'color: inherit']));
    // Code callouts (#2010, #2396): the glyph of `codeStyle.callouts` on code lines,
    // explanation-list markers, and inline `:conum[n]` citations.
    const co = cs.callouts;
    const boxed = co.glyph !== 'plain' && co.glyph !== 'parenthesised' && co.glyph !== 'bracketed';
    const filled = co.glyph === 'circledFilled' || co.glyph === 'squareFilled';
    const ink = co.color?.hex ?? (filled ? '#ffffff' : boxed ? co.background.hex : cs.lineNumberColor.hex);
    out.push(rule('.pt-conum', [
      'display: inline-block', 'margin-left: 0.75em', `font-size: ${round(dimensionToPx(co.fontSize, dpi, codePx) / codePx)}em`,
      `font-weight: ${co.fontWeight}`, co.fontFamily && fam(co.fontFamily), `color: ${ink}`, 'text-align: center', 'text-indent: 0',
      boxed && 'min-width: 1.3em', boxed && 'line-height: 1.3em', boxed && 'padding: 0 0.15em', 'box-sizing: border-box',
      filled && `background-color: ${co.background.hex}`, boxed && !filled && `border: 0.09em solid ${co.background.hex}`,
      boxed && (co.glyph.startsWith('circled') ? 'border-radius: 0.65em' : 'border-radius: 0.18em'),
      '-webkit-user-select: none', 'user-select: none',
    ]));
    out.push(rule('.pt-conum.pt-conum-next', ['margin-left: 0.3em']));
    if (co.glyph !== 'parenthesised') out.push(rule('.pt-conum-p', ['display: none']));
    const listGlyph = co.list.glyph ?? co.glyph;
    const listBoxed = listGlyph !== 'plain' && listGlyph !== 'parenthesised' && listGlyph !== 'bracketed';
    const listFilled = listGlyph === 'circledFilled' || listGlyph === 'squareFilled';
    const listInk = co.color?.hex ?? (listFilled ? '#ffffff' : listBoxed ? co.background.hex : cs.lineNumberColor.hex);
    out.push(rule('ol > li > .pt-lbl.pt-conum:first-child, li > .pt-lbl.pt-conum:first-child', [
      'min-width: 1.3em', 'margin-left: 0', 'margin-inline-start: -1.6em', 'margin-right: 0.4em', 'padding: 0 0.15em',
      'font-size: 0.8em', `color: ${listInk}`,
      listGlyph !== co.glyph && (listFilled ? `background-color: ${co.background.hex}` : 'background-color: transparent'),
      listGlyph !== co.glyph && (listBoxed && !listFilled ? `border: 0.09em solid ${co.background.hex}` : 'border: none'),
      listGlyph !== co.glyph && (listBoxed ? (listGlyph.startsWith('circled') ? 'border-radius: 0.65em' : 'border-radius: 0.18em') : 'border-radius: 0'),
    ]));
    out.push(rule('.pt-chip-__postext-conum', [
      `font-size: ${round(dimensionToPx(co.fontSize, dpi, bodyPx) / bodyPx)}em`,
      `font-weight: ${co.fontWeight}`, co.fontFamily && fam(co.fontFamily), `color: ${ink}`, 'text-align: center',
      'box-sizing: border-box',
      boxed ? 'min-width: 1.3em' : 'min-width: 0',
      boxed ? 'line-height: 1.3em' : 'line-height: 1',
      boxed ? 'padding: 0 0.15em' : 'padding: 0',
      filled && `background-color: ${co.background.hex}`, boxed && !filled && `border: 0.09em solid ${co.background.hex}`,
      boxed ? (co.glyph.startsWith('circled') ? 'border-radius: 0.65em' : 'border-radius: 0.18em') : 'border-radius: 0',
      'vertical-align: 0.06em',
    ]));
    out.push(rule('a.pt-ref .pt-chip-__postext-conum, a.pt-ref .pt-chip-__postext-conum strong', [`color: ${ink}`]));
  }
  // Drop caps (#623): float the initial on the start side, sized to
  // `lines`. CSS `initial-letter` only applies to `::first-letter` in
  // Chromium/WebKit (not to `<span>`), so a floated span renders reliably
  // across every reading system.
  if (options.dropCaps && options.dropCaps.length > 0) {
    const bodyHang = body.hangingIndent && px(body.firstLineIndent) > 0;
    out.push(rule('.pt-has-dropcap', ['text-indent: 0', bodyHang && 'padding-inline-start: 0']));
    out.push(rule('.pt-dropcap', ['float: left', 'line-height: 0.85', 'margin: 0.05em 0.1em 0 0', 'text-indent: 0']));
    out.push(rule('[dir="rtl"] .pt-dropcap, p[dir="rtl"] .pt-dropcap', ['float: right', 'margin: 0.05em 0 0 0.1em']));
    for (const shape of options.dropCaps) {
      const [lines] = shape.split('-').map(Number) as [number, number];
      out.push(rule(`.pt-dropcap-${shape}`, [`font-size: ${round(lines * 1.25)}em`]));
    }
  }
  // Text wrap (#627): a figure or a box floated to its side; what cannot
  // run beside it in print (headings, other figures, tables, boxes,
  // formulas, poems) clears it.
  if (options.wraps) {
    out.push(rule('.pt-wrap', ['margin-top: 0', 'margin-bottom: 1em']));
    out.push(rule('.pt-wrap-left', ['float: left', 'clear: left']));
    out.push(rule('.pt-wrap-right', ['float: right', 'clear: right']));
    out.push(rule('.pt-wrap img', ['max-width: 100%', 'height: auto']));
    out.push(rule('h1, h2, h3, h4, h5, h6, figure:not(.pt-wrap), .pt-table, table, aside:not(.pt-wrap), .pt-math-display, .pt-stanza, .pt-verse', ['clear: both']));
  }
  if (options.verse) {
    // The poem as wide as its widest bayt, centred: its hemistichs share
    // one width, as in print, instead of drifting to the screen's edges.
    out.push(rule('.pt-verse', ['width: fit-content', 'max-width: 100%', 'margin: 0.5em auto', 'text-indent: 0']));
    out.push(rule('.pt-bayt', [
      'display: grid',
      'grid-template-columns: minmax(0, 1fr) auto minmax(0, 1fr)',
      'column-gap: 1em',
      'margin: 0',
      'text-indent: 0',
      'text-align: start',
      'hyphens: manual',
      'page-break-inside: avoid',
      'break-inside: avoid',
    ]));
    out.push(rule('.pt-sadr', ['grid-column: 1', 'text-align: start']));
    out.push(rule('.pt-verse-ornament', ['grid-column: 2', 'text-align: center']));
    out.push(rule('.pt-ajuz', ['grid-column: 3', 'text-align: end']));
    out.push(rule('.pt-bayt-single .pt-sadr', ['grid-column: 1 / -1', 'text-align: center']));
    out.push('@media (max-width: 30em) {\n' +
      '  .pt-bayt { display: block; }\n' +
      '  .pt-sadr, .pt-ajuz { display: block; }\n' +
      '  .pt-verse-ornament { display: none; }\n' +
      '}\n');
  }
  return {
  };
}
