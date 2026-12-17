// The book stylesheet's rules for notes, contents, bibliography and index,
// maths, chips, swatches, scores, exercises and the Chinese and Japanese marks
// (#1276: split out of css.ts).
import { rule, ALIGN, dotsRule, legibleOnLight, darkPageFallback, DARK_PAGE_INK_LUMINANCE } from './helpers.js';
import { round, idOf } from '../inline.js';
import type { ResolvedConfig, Dimension, ColorValue, ResolvedBodyTextConfig, ResolvedMarkStyleConfig } from 'postext';
import type { StylesheetOptions, CssRule } from './types.js';

/** What createApparatusRules takes from bookStylesheet. */
export interface ApparatusRulesDeps {
  config: ResolvedConfig;
  options: StylesheetOptions;
  dpi: number;
  body: ResolvedBodyTextConfig;
  bodyPx: number;
  fam: (f: string) => string;
  lh: (d: Dimension, fontPx: number) => string;
  color: (c: ColorValue | undefined, prop?: string) => string | undefined;
  px: (d: Dimension, basePx?: number) => number;
  out: (string | CssRule)[];
}

export function createApparatusRules(deps: ApparatusRulesDeps) {
  const {
    config, options, dpi, body, bodyPx, fam, lh, color, px, out
  } = deps;
  // --- notes, contents, bibliography, index -------------------------------
  const fn = config.footnotes;
  const fnPx = px(fn.fontSize);
  out.push(rule('.pt-footnotes', ['margin-block-start: 2em', 'border-block-start: 1px solid currentColor', 'padding-block-start: 0.5em']));
  out.push(rule('aside.pt-footnote', [
    `font-size: ${round(fnPx / bodyPx)}em`,
    lh(fn.lineHeight, fnPx),
    color(fn.color),
    fn.textAlign && `text-align: ${ALIGN[fn.textAlign] ?? 'start'}`,
    `margin-block-end: ${round(px(fn.spaceBetween, fnPx) / fnPx)}em`,
  ]));
  const bodyHang = body.hangingIndent && px(body.firstLineIndent) > 0;
  out.push(rule('aside.pt-footnote p', ['text-indent: 0', bodyHang && 'padding-inline-start: 0']));
  out.push(rule('a.pt-noteref', ['text-decoration: none', color(body.referenceColor)]));
  out.push(rule('a[role="doc-backlink"]', ['text-decoration: none']));
  out.push(rule('nav.pt-toc ol', ['list-style: none', 'padding-inline-start: 0']));
  out.push(rule('nav.pt-toc li', ['display: block', 'margin-block-start: 0.3em']));
  out.push(rule('nav.pt-toc a', ['text-decoration: none', 'color: inherit']));
  out.push(rule('nav.pt-toc li > .pt-lbl:first-child', ['float: none', 'display: inline-block', 'margin-inline-start: 0', 'padding-inline-end: 0', 'min-width: 2em']));
  out.push(rule('.pt-toc-part', ['font-weight: bold', 'margin-block-start: 0.8em']));
  out.push(rule('.pt-toc-subtitle', ['font-style: italic', 'font-size: 0.9em']));
  const bib = config.citations.bibliography;
  const bibPx = px(bib.fontSize);
  const bibHang = round(px(bib.hangingIndent, bibPx) / bibPx);
  const bibGap = round(px(bib.entrySpacing, bibPx) / bibPx);
  out.push(rule('p.pt-bib-title', [
    bibPx !== bodyPx && `font-size: ${round(bibPx / bodyPx)}em`,
    bib.lineHeight && lh(bib.lineHeight, bibPx),
    'text-indent: 0',
    bodyHang && 'padding-inline-start: 0',
    'margin-block-start: 1em',
    'margin-block-end: 0.4em',
    'text-align: start',
    'page-break-after: avoid',
    'break-after: avoid',
  ]));
  out.push(rule('p.pt-bib', [
    bibPx !== bodyPx && `font-size: ${round(bibPx / bodyPx)}em`,
    bib.lineHeight && lh(bib.lineHeight, bibPx),
    `padding-inline-start: ${bibHang}em`,
    `text-indent: -${bibHang}em`,
    'margin-block-start: 0.6em',
    `margin-block-end: ${bibGap}em`,
    'text-align: start',
    'hyphens: manual',
  ]));
  // Keep the 0.6em lead-in only before the first entry of an untitled list (#2154).
  out.push(rule('p.pt-bib + p.pt-bib, p.pt-bib-title + p.pt-bib', ['margin-block-start: 0']));
  out.push(rule('p.pt-bib a', ['overflow-wrap: anywhere']));
  // A glossary (#1988, #2370): term and definition on one line, turnovers hung;
  // honour config.glossary.paragraphStyle when configured.
  const glsStyle = config.glossary?.paragraphStyle
    ? config.paragraphStyles.find((s) => s.id === config.glossary!.paragraphStyle)
    : undefined;
  if (glsStyle) {
    const gPx = px(glsStyle.fontSize);
    const gHang = px(glsStyle.hangingIndent, gPx);
    const gIndent = gHang > 0 ? round(gHang / gPx) : 1.5;
    const gGap = round(px(glsStyle.spaceBetween, gPx) / gPx);
    const { darkPage, ink: darkInk } = darkPageFallback(config.page.backgroundColor);
    const inkMax = darkPage ? DARK_PAGE_INK_LUMINANCE : 0.85;
    const gCol = legibleOnLight(glsStyle.color, [body.color, darkInk], inkMax) ?? glsStyle.color;
    const gNoHyphens = glsStyle.hyphenation === false;
    out.push(rule('dl.pt-gls', [
      'margin: 0',
      glsStyle.fontFamily !== body.fontFamily && fam(glsStyle.fontFamily),
      gPx !== bodyPx && `font-size: ${round(gPx / bodyPx)}em`,
      lh(glsStyle.lineHeight, gPx),
      gCol.hex !== body.color.hex && color(gCol),
      `text-align: ${ALIGN[glsStyle.textAlign] ?? 'start'}`,
      gNoHyphens ? 'hyphens: none' : 'hyphens: manual',
      gNoHyphens && '-epub-hyphens: none',
      gNoHyphens && '-webkit-hyphens: none',
    ]));
    out.push(rule('dl.pt-gls > div', [
      `padding-inline-start: ${gIndent}em`,
      `text-indent: -${gIndent}em`,
      `margin-block-end: ${gGap}em`,
    ]));
    const rawBold = glsStyle.boldColor ?? (gCol.hex !== body.color.hex ? gCol : undefined);
    const gBoldCol = legibleOnLight(rawBold, [body.boldColor, gCol, darkInk], inkMax);
    const gBoldDecls = [
      gBoldCol && color(gBoldCol),
      glsStyle.boldFontWeight !== body.boldFontWeight && `font-weight: ${glsStyle.boldFontWeight}`,
    ];
    if (gBoldDecls.some(Boolean)) out.push(rule('dl.pt-gls strong, dl.pt-gls b', gBoldDecls));
    const rawItalic = glsStyle.italicColor ?? (gCol.hex !== body.color.hex ? gCol : undefined);
    const gItalicCol = legibleOnLight(rawItalic, [body.italicColor, gCol, darkInk], inkMax);
    if (gItalicCol && gItalicCol.hex !== body.italicColor?.hex) {
      out.push(rule('dl.pt-gls em, dl.pt-gls i', [color(gItalicCol)]));
    }
    out.push(rule('dl.pt-gls strong em, dl.pt-gls strong i, dl.pt-gls b em, dl.pt-gls b i', ['color: inherit']));
  } else {
    out.push(rule('dl.pt-gls', ['margin: 0', 'text-align: start', 'hyphens: manual']));
    out.push(rule('dl.pt-gls > div', ['padding-inline-start: 1.5em', 'text-indent: -1.5em', 'margin-block-end: 0.35em']));
  }
  out.push(rule('dl.pt-gls dt, dl.pt-gls dd', ['display: inline', 'margin: 0']));
  // Margin glossary definitions (`glossary.margin`, #1989, #2387): rendered as
  // compact `<aside class="pt-margin-gloss">` right after the defining paragraph.
  const gm = config.glossary?.margin;
  if (gm?.enabled) {
    const gmStyle = gm.paragraphStyle
      ? config.paragraphStyles.find((s) => s.id === gm.paragraphStyle)
      : undefined;
    const { darkPage, ink: darkInk } = darkPageFallback(config.page.backgroundColor);
    const inkMax = darkPage ? DARK_PAGE_INK_LUMINANCE : 0.85;
    if (gmStyle) {
      const mPx = px(gmStyle.fontSize);
      const mCol = legibleOnLight(gmStyle.color, [body.color, darkInk], inkMax) ?? gmStyle.color;
      const rawBold = gmStyle.boldColor ?? (mCol.hex !== body.color.hex ? mCol : undefined);
      const mBoldCol = legibleOnLight(rawBold, [body.boldColor, mCol, darkInk], inkMax);
      const borderCol = mBoldCol ?? mCol;
      const mNoHyphens = gmStyle.hyphenation === false;
      out.push(rule('aside.pt-margin-gloss', [
        'margin: 0.45em 0 0.85em',
        'padding-inline-start: 0.75em',
        `border-inline-start: 2px solid ${borderCol.hex}`,
        gmStyle.fontFamily !== body.fontFamily && fam(gmStyle.fontFamily),
        mPx !== bodyPx && `font-size: ${round(mPx / bodyPx)}em`,
        lh(gmStyle.lineHeight, mPx),
        mCol.hex !== body.color.hex && color(mCol),
        `text-align: ${ALIGN[gmStyle.textAlign] ?? 'start'}`,
        mNoHyphens ? 'hyphens: none' : 'hyphens: manual',
        mNoHyphens && '-epub-hyphens: none',
        mNoHyphens && '-webkit-hyphens: none',
      ]));
      const mBoldDecls = [
        mBoldCol && color(mBoldCol),
        gmStyle.boldFontWeight !== body.boldFontWeight && `font-weight: ${gmStyle.boldFontWeight}`,
      ];
      if (mBoldDecls.some(Boolean)) out.push(rule('aside.pt-margin-gloss strong, aside.pt-margin-gloss b', mBoldDecls));
      const rawItalic = gmStyle.italicColor ?? (mCol.hex !== body.color.hex ? mCol : undefined);
      const mItalicCol = legibleOnLight(rawItalic, [body.italicColor, mCol, darkInk], inkMax);
      if (mItalicCol && mItalicCol.hex !== body.italicColor?.hex) {
        out.push(rule('aside.pt-margin-gloss em, aside.pt-margin-gloss i', [color(mItalicCol)]));
      }
    } else {
      out.push(rule('aside.pt-margin-gloss', [
        'margin: 0.45em 0 0.85em',
        'padding-inline-start: 0.75em',
        'border-inline-start: 2px solid currentColor',
        'font-size: 0.85em',
        'text-align: start',
      ]));
    }
    out.push(rule('aside.pt-margin-gloss p', [
      'text-indent: 0',
      bodyHang && 'padding-inline-start: 0',
      'margin: 0 0 0.35em',
    ]));
    out.push(rule('aside.pt-margin-gloss p:last-child', ['margin-block-end: 0']));
  }
  out.push(rule('dfn', ['font-style: inherit']));
  out.push(rule('abbr[title]', ['text-decoration: none']));
  // Index group heads and entries (#2121): honour config.index and
  // config.index.groups typography, hang turnover lines, and indent each
  // sub-entry level in the index's own em.
  const ix = config.index;
  const ixPx = px(ix.fontSize);
  const g = ix.groups;
  const gPx = px(g.fontSize);
  const gMarginTop = round(px(g.marginTop, gPx) / gPx);
  out.push(rule('p.pt-index-group', [
    g.fontFamily !== body.fontFamily && fam(g.fontFamily),
    gPx !== bodyPx && `font-size: ${round(gPx / bodyPx)}em`,
    `font-weight: ${g.fontWeight}`,
    g.italic && 'font-style: italic',
    g.color.hex !== body.color.hex && color(g.color),
    'text-indent: 0',
    bodyHang && 'padding-inline-start: 0',
    `margin-block-start: ${gMarginTop > 0 ? `${gMarginTop}em` : '0'}`,
    'page-break-after: avoid',
    'break-after: avoid',
  ]));
  const turnover = round(px(ix.turnoverIndent, ixPx) / ixPx);
  const step = round(px(ix.indent, ixPx) / ixPx);
  const entryGap = round(px(ix.entrySpacing, ixPx) / ixPx);
  out.push(rule('p.pt-index-entry', [
    ix.fontFamily !== body.fontFamily && fam(ix.fontFamily),
    ixPx !== bodyPx && `font-size: ${round(ixPx / bodyPx)}em`,
    lh(ix.lineHeight, ixPx),
    ix.fontWeight !== body.fontWeight && `font-weight: ${ix.fontWeight}`,
    ix.color.hex !== body.color.hex && color(ix.color),
    `padding-inline-start: ${turnover}em`,
    `text-indent: -${turnover}em`,
    entryGap > 0 && `margin-block-start: ${entryGap}em`,
    'text-align: start',
    'hyphens: manual',
  ]));
  for (const level of [1, 2, 3]) {
    out.push(rule(`p.pt-index-l${level}`, [
      `margin-inline-start: ${round(step * level)}em`,
      entryGap > 0 && 'margin-block-start: 0',
    ]));
  }

  // --- maths, chips, swatches, Chinese marks ------------------------------
  out.push(rule('.pt-math-display', ['position: relative', 'text-align: center', 'margin: 0.5em 0', 'text-indent: 0', bodyHang && 'padding-inline-start: 0', 'overflow-x: auto']));
  out.push(rule('.pt-math-display svg', ['max-width: 100%', 'height: auto']));
  // Music scores (#1172): systems as wide as the column, a little air
  // between two.
  out.push(rule('.pt-score', ['margin: 0.75em 0', 'text-indent: 0', bodyHang && 'padding-inline-start: 0']));
  out.push(rule('.pt-score-system', ['display: block', 'width: 100%', 'height: auto', 'margin: 0 0 0.4em']));
  out.push(rule('.pt-math', ['position: relative', 'white-space: nowrap']));
  out.push(rule('.pt-math svg', ['display: inline']));
  // A formula's MathML beside its drawing (#1959): read, not seen; anchored
  // inside its math box so it never extends a scroll container (#2222).
  out.push(rule('.pt-sr', ['position: absolute', 'left: 0', 'top: 0', 'width: 1px', 'height: 1px', 'margin: -1px', 'padding: 0', 'overflow: hidden', 'clip: rect(0 0 0 0)', 'clip-path: inset(50%)', 'white-space: nowrap', 'border: 0']));
  out.push(rule('.pt-swatch', ['display: inline-block', 'width: 0.8em', 'height: 0.8em', 'border: 1px solid currentColor', 'vertical-align: baseline']));
  out.push(rule('.pt-chip', ['display: inline-block', 'padding: 0 0.3em', 'border-radius: 0.2em', 'text-indent: 0', 'line-height: 1.2', 'white-space: nowrap', 'max-width: 100%']));
  out.push(rule('.pt-chip-empty', ['height: 1.2em', 'vertical-align: -0.25em']));
  out.push(rule('.pt-chip strong, .pt-chip b, .pt-chip em, .pt-chip i', ['color: inherit']));
  out.push(rule('aside.pt-callout .pt-chip strong, aside.pt-callout .pt-chip b, aside.pt-callout .pt-chip em, aside.pt-callout .pt-chip i', ['color: inherit']));
  for (const c of config.chipStyles) {
    const cPx = c.fontSize ? px(c.fontSize) : bodyPx;
    const padX = round(px(c.paddingX, cPx) / cPx);
    const padT = round(px(c.paddingTop ?? c.paddingY, cPx) / cPx);
    const padB = round(px(c.paddingBottom ?? c.paddingY, cPx) / cPx);
    const minW = c.minWidth ? round(px(c.minWidth, cPx) / cPx) : 0;
    out.push(rule(`.${idOf('pt-chip-', c.id)}`, [
      c.backgroundEnabled && color(c.background, 'background-color'),
      // A blank to write on (#1227) is underlined, not boxed.
      px(c.borderWidth) > 0 && `${c.underline ? 'border-bottom' : 'border'}: ${round(px(c.borderWidth) * (96 / dpi))}px ${c.underline ?? 'solid'} ${c.borderColor.hex}`,
      px(c.borderRadius) > 0 && `border-radius: ${round(px(c.borderRadius, cPx) / cPx)}em`,
      padT === padB ? `padding: ${padT}em ${padX}em` : `padding: ${padT}em ${padX}em ${padB}em`,
      minW > 0 && `min-width: ${minW}em`,
      minW > 0 && `min-width: min(${minW}em, 100%)`,
      minW > 0 && 'box-sizing: border-box',
      minW > 0 && 'text-align: center',
      c.fontFamily && fam(c.fontFamily),
      c.fontSize && `font-size: ${round(cPx / bodyPx)}em`,
      c.color && color(c.color),
      c.bold && 'font-weight: bold',
      c.italic && 'font-style: italic',
    ]));
  }
  // Inline code chips (`codeStyle.inline`, #2194): the engine sets them with
  // the synthetic `__postext-code` chip style id.
  const ic = config.codeStyle?.inline;
  if (ic) {
    const cPx = px(ic.fontSize);
    const rad = round(px(ic.borderRadius, cPx) / cPx);
    out.push(rule('.pt-chip-__postext-code', [
      ic.background && color(ic.background, 'background-color'),
      ic.borderColor && px(ic.borderWidth) > 0 && `border: ${round(px(ic.borderWidth) * (96 / dpi))}px solid ${ic.borderColor.hex}`,
      `border-radius: ${rad > 0 ? `${rad}em` : '0'}`,
      `padding: ${round(px(ic.paddingY, cPx) / cPx)}em ${round(px(ic.paddingX, cPx) / cPx)}em`,
      fam(ic.fontFamily),
      `font-size: ${round(cPx / bodyPx)}em`,
      ic.color && color(ic.color),
      ic.bold && 'font-weight: bold',
      ic.italic && 'font-style: italic',
    ]));
  }
  // Highlight marks (`:mark[…]{style="id"}`, #2273): `<mark class="pt-mk pt-mk-<id>">`.
  // `mark.pt-mk` takes the first configured style as fallback (for bare `:mark[…]`
  // or unknown ids) and resets the UA yellow default; each style overrides it cleanly.
  const hexAlpha = (hex: string, pct: number): string => {
    if (pct >= 100) return hex;
    const raw = hex.trim().replace(/^#/, '');
    const full = raw.length === 3 ? raw.split('').map((c) => c + c).join('') : raw;
    if (!/^[0-9a-f]{6}$/i.test(full)) return hex;
    return `rgba(${parseInt(full.slice(0, 2), 16)}, ${parseInt(full.slice(2, 4), 16)}, ${parseInt(full.slice(4, 6), 16)}, ${round(pct / 100)})`;
  };
  const markDecls = (m: ResolvedMarkStyleConfig): (string | false | undefined)[] => {
    const padX = round(Math.max(0, px(m.paddingX, bodyPx)) / bodyPx);
    const padT = round(Math.max(0, px(m.paddingTop ?? m.paddingY, bodyPx)) / bodyPx);
    const padB = round(Math.max(0, px(m.paddingBottom ?? m.paddingY, bodyPx)) / bodyPx);
    const rad = round(Math.max(0, px(m.borderRadius, bodyPx)) / bodyPx);
    const brk = m.decorationBreak === 'clone' ? 'clone' : 'slice';
    const ln = m.line;
    return [
      m.backgroundEnabled ? `background-color: ${hexAlpha(m.background.hex, m.opacity)}` : 'background-color: transparent',
      m.color ? color(m.color) : 'color: inherit',
      `border-radius: ${rad > 0 ? `${rad}em` : '0'}`,
      padT === padB ? `padding: ${padT}em ${padX}em` : `padding: ${padT}em ${padX}em ${padB}em`,
      `-webkit-box-decoration-break: ${brk}`,
      `box-decoration-break: ${brk}`,
      ln ? `text-decoration-line: ${ln.position === 'through' ? 'line-through' : 'underline'}` : 'text-decoration: none',
      ln && `text-decoration-style: ${ln.style}`,
      ln?.color && color(ln.color, 'text-decoration-color'),
      ln?.thickness && `text-decoration-thickness: ${round(px(ln.thickness, bodyPx) / bodyPx)}em`,
    ];
  };
  const markStyles = config.markStyles ?? [];
  if (markStyles.length > 0) {
    out.push(rule('mark.pt-mk', markDecls(markStyles[0]!)));
    if (markStyles.every((m) => Boolean(m.color))) {
      out.push(rule('mark.pt-mk strong, mark.pt-mk b, mark.pt-mk em, mark.pt-mk i', ['color: inherit']));
    }
    for (const m of markStyles) {
      const cls = idOf('pt-mk-', m.id);
      out.push(rule(`mark.${cls}`, markDecls(m)));
      if (m.color) {
        out.push(rule(`mark.${cls} strong, mark.${cls} b, mark.${cls} em, mark.${cls} i`, ['color: inherit']));
      }
    }
  }
  // Character styles (`:span[…]{style="id"}`, #1488): the face, size,
  // weight, slant, colour and tracking of the run (its capitals are in
  // its text, set by the engine in the book's language). Every value was
  // checked when the configuration was resolved (a hex colour, a length,
  // a weight in steps of 100) and the family is quoted. A highlight style
  // named by a character style rides on `seg.mark` and renders via `<mark>`.
  for (const s of config.characterStyles ?? []) {
    const sPx = s.fontSize ? px(s.fontSize) : bodyPx;
    out.push(rule(`.${idOf('pt-cs-', s.id)}`, [
      s.fontFamily && fam(s.fontFamily),
      s.fontSize && `font-size: ${round(sPx / bodyPx)}em`,
      s.fontWeight !== undefined && `font-weight: ${s.fontWeight}`,
      s.italic && 'font-style: italic',
      s.color && color(s.color),
      s.letterSpacing && `letter-spacing: ${round(px(s.letterSpacing) / sPx)}em`,
      s.wordSpacing && `word-spacing: ${round(px(s.wordSpacing) / sPx)}em`,
      s.smallCaps && 'font-variant: small-caps',
    ]));
  }
  // Exercises (#1231): a blank holds its input, a drawn box its picture
  // (and, the script running, the controls laid over it); the answer key
  // for a reader with no script follows the exercise.
  out.push(rule('.pt-ex-slot', ['position: relative']));
  out.push(rule('.pt-ex-blank', ['height: 1.2em', 'vertical-align: -0.25em']));
  out.push(rule('.pt-ex-blank > input', ['box-sizing: border-box', 'width: 100%', 'height: 100%', 'margin: 0', 'padding: 0', 'border: 0', 'background: transparent', 'color: inherit', 'font: inherit', 'text-align: center']));
  out.push(rule('.pt-ex-drawn', ['position: relative', 'margin: 0.4em 0', 'text-indent: 0', 'max-width: 100%']));
  out.push(rule('.pt-ex-drawn > svg', ['display: block', 'overflow: visible', 'width: 100%', 'height: auto']));
  out.push(rule('.pt-ex-static', ['margin: 0.6em 0 0', 'font-size: 0.9em', 'text-indent: 0']));
  out.push(rule('.pt-ex-static > summary', ['cursor: pointer']));
  out.push(rule('.pt-sc', ['font-variant: small-caps']));
  // Chinese/Japanese emphasis dots, proper-name lines, book-title wavy lines
  // and side lines (#2126): honour cjk.annotationColor and place proper-name
  // and book-title lines under horizontal text and left of vertical text.
  const markColor = config.cjk.annotationColor;
  out.push(rule('.pt-dots', [
    'font-style: normal',
    'text-emphasis: filled dot',
    '-epub-text-emphasis-style: filled dot',
    '-webkit-text-emphasis-style: filled dot',
    'text-emphasis-position: under right',
    '-webkit-text-emphasis-position: under right',
    markColor && color(markColor, 'text-emphasis-color'),
    markColor && color(markColor, '-epub-text-emphasis-color'),
    markColor && color(markColor, '-webkit-text-emphasis-color'),
  ]));
  // Other shapes and sides (the Japanese sesame over the text, #428),
  // sorted so the stylesheet is the same whatever order they were read in.
  for (const cls of [...(options.dots ?? [])].sort()) out.push(dotsRule(cls));
  const underSide = ['text-underline-position: under left', '-epub-text-underline-position: under left', '-webkit-text-underline-position: under left'];
  const markDecColor = markColor && color(markColor, 'text-decoration-color');
  out.push(rule('.pt-proper', ['text-decoration: underline', 'text-decoration-skip-ink: none', ...underSide, markDecColor]));
  out.push(rule('.pt-book', ['text-decoration: underline wavy', 'text-decoration-skip-ink: none', ...underSide, markDecColor]));
  out.push(rule('.pt-proper + .pt-proper, .pt-book + .pt-book', ['margin-inline-start: 0.1em']));
  // Side lines (傍線): under horizontal text and left of vertical text, or
  // over and right of it; one unbroken line, descenders and all.
  out.push(rule('.pt-side', ['text-decoration-line: underline', 'text-decoration-skip-ink: none', ...underSide, markDecColor]));
  out.push(rule('.pt-side.pt-side-over', ['text-decoration-line: overline']));
  for (const style of ['double', 'wavy', 'dotted']) out.push(rule(`.pt-side.pt-side-${style}`, [`text-decoration-style: ${style}`]));
  out.push(rule('.pt-tcy', ['text-combine-upright: all', '-epub-text-combine: horizontal', '-webkit-text-combine: horizontal']));
  out.push(rule('.pt-upright', ['text-orientation: upright', '-epub-text-orientation: upright', '-webkit-text-orientation: upright']));
  out.push(rule('.pt-sideways', ['text-orientation: sideways', '-epub-text-orientation: sideways', '-webkit-text-orientation: sideways']));
  // Warichu inline notes (#2127): honour cjk.warichu colour (falling back to
  // cjk.annotationColor) and an explicit fontSize, keeping 0.6em for the
  // print 0.5em default so the single-row reflowable note stays legible.
  const warichu = config.cjk.warichu;
  const warichuColor = warichu.color ?? config.cjk.annotationColor;
  const warichuSize = warichu.fontSize.unit === 'em' || warichu.fontSize.unit === 'rem'
    ? round(warichu.fontSize.value)
    : round(px(warichu.fontSize) / bodyPx);
  out.push(rule('.pt-warichu', [
    `font-size: ${warichuSize !== 0.5 ? warichuSize : 0.6}em`,
    warichuColor && color(warichuColor),
  ]));
  // Ruby readings (#2125): honour cjk.ruby face, size and colour in
  // reflowable EPUB, keeping the face regular when a separate font is set.
  const ruby = config.cjk.ruby;
  const rubyColor = ruby.color ?? config.cjk.annotationColor;
  const rubySize = ruby.fontSize.unit === 'em' || ruby.fontSize.unit === 'rem'
    ? round(ruby.fontSize.value)
    : round(px(ruby.fontSize) / bodyPx);
  out.push(rule('rt', [
    ruby.fontFamily && fam(ruby.fontFamily),
    ruby.fontFamily && 'font-weight: 400',
    ruby.fontFamily && 'font-style: normal',
    `font-size: ${rubySize}em`,
    rubyColor && color(rubyColor),
  ]));
  out.push(rule('ruby.pt-ruby-under', ['ruby-position: under', '-epub-ruby-position: under', '-webkit-ruby-position: after']));
  out.push(rule('ruby.pt-ruby-right', ['ruby-position: inter-character']));
  // Zhuyin (bopomofo) sets its symbols at 60 % of the ruby size (0.3 em for
  // the 0.5 em default), matching canvas/PDF (ZHUYIN_SIZE_RATIO), so three
  // stacked symbols fit beside one character without spreading Hanzi apart (#2129).
  out.push(rule('ruby.pt-ruby-zhuyin rt', [`font-size: ${round(rubySize * 0.6)}em`, 'line-height: 1']));
  // Kanbun marks (訓点, #2192): honour cjk.kunten size and colour (falling back
  // to cjk.annotationColor), keep base + marks together without mid-mark breaks,
  // and raise 送り仮名 (right of vertical text) / lower 返り点 (left).
  const kunten = config.cjk.kunten;
  const kuntenColor = kunten.color ?? config.cjk.annotationColor;
  const kuntenSize = kunten.fontSize.unit === 'em' || kunten.fontSize.unit === 'rem'
    ? round(kunten.fontSize.value)
    : round(px(kunten.fontSize) / bodyPx);
  out.push(rule('.pt-kunten', ['white-space: nowrap']));
  out.push(rule('.pt-okuri, .pt-kaeri', [
    `font-size: ${kuntenSize}em`,
    'line-height: 0',
    kuntenColor && color(kuntenColor),
  ]));
  out.push(rule('.pt-okuri', ['vertical-align: super']));
  out.push(rule('.pt-kaeri', ['vertical-align: sub']));
  out.push(rule('.pt-tate', [
    `font-size: ${kuntenSize}em`,
    'line-height: 0',
    kuntenColor && color(kuntenColor),
  ]));
  out.push(rule('.pt-marker', ['height: 0']));
  // Japanese note markers (JLReq §4.2.3), only in a book that sets them.
  // In the line gap: a box of no advance, its text running back from it
  // (right to left, inline-start being the end), its baseline raised past
  // the text's em box (0.88 em over its baseline) without growing the
  // line. Right of a vertical line: reduced, its box against
  // the line's right side.
  const marker = config.footnotes.markerPosition;
  if (marker === 'side' || marker === 'right') {
    const size = config.footnotes.markerSize;
    const em = size.unit === 'em' || size.unit === 'rem' ? size.value : px(size) / bodyPx;
    if (marker === 'side') {
      out.push(rule('.pt-note-side', ['display: inline-block', 'inline-size: 0', 'direction: rtl', 'white-space: nowrap', 'line-height: 0', `font-size: ${round(em)}em`, `vertical-align: ${round(0.88 / em + 0.12)}em`]));
      out.push(rule('.pt-note-side > span', ['direction: ltr', 'unicode-bidi: isolate']));
    } else {
      out.push(rule('.pt-note-right', [`font-size: ${round(em)}em`, 'vertical-align: text-top', 'line-height: 0']));
    }
  }
  return {
  };
}
