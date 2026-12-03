import type {
  CalloutStyleConfig,
  HeadingStyleConfig,
  ParagraphStyleConfig,
  PostextConfig,
} from 'postext';
import { defaultResourceTypes } from 'postext';
import { guideLang, type GuideLang } from '../defaultResources/lang.js';
import {
  CODE, DISPLAY, GUIDE_COVER_RESOURCE_ID, GUIDE_FOLIO, HEAD, M_BOTTOM, M_INNER, M_OUTER, M_TOP, PAGE_H, PAGE_W, SANS, TEXT, TEXT_W,
  at, box, col, colorPalette, guideCodeStyle, image, mm, openerBand, pt, rule, slot, text, type TextOpts,
} from './guideKit.js';
import { createChineseGuideConfig } from './guideConfigZh.js';
import { createArabicGuideConfig } from './guideConfigAr.js';
import { createJapaneseGuideConfig } from './guideConfigJa.js';
import { guideCover, guideCoverStyles, guideProduction } from './guidePrintCover.js';
import { FEATURE_NAMES, asideCallout, colophonCallout, exerciseCallouts, guideChipStyles, guideExerciseStyles, guideMarkStyles, indexHeadingStyle, sheetCallouts, sheetTemplate, type FeatureFaces, type FeatureOptions } from './guideFeatures.js';

export { GUIDE_COVER_RESOURCE_ID, GUIDE_PART_COLOURS } from './guideKit.js';

// The design of the built-in Postext guide: a 21 × 28 cm two-column book in
// the colours and typefaces of the Postext brand (Fraunces for display, Lora
// for the text, Geist for labels, Bricolage Grotesque for section headings,
// gilt and blue on dark ink). A cover, a
// self-numbering contents page, four part dividers — each recolouring the
// palette-linked `band` colour with `:::part{palette=…}` — chapter openers
// on a full-bleed band, running heads, and the callout styles the guide
// uses to show the engine at work. Every font is served by Google Fonts, so
// the preset carries no font files.
//
// The Chinese and Japanese editions are vertical books bound on the right,
// designed in `guideConfigZh.ts` and `guideConfigJa.ts` on the same page
// and palette; the Arabic edition is set right to left and bound on the
// right, in Arabic faces, designed in `guideConfigAr.ts`.
//
// Geometry: a 170 mm text area in two 80.5 mm columns keeps the page/column
// width ratio the example figures are drawn for (≈ 2.11, see
// `defaultResources`), so their type comes out the same size at both spans.

/** The Latin editions. */
type LatinLang = Exclude<GuideLang, 'zh-Hans' | 'ar' | 'ja'>;

const GUTTER = 9;
/** The boxes of the Latin editions: Geist on a 12 pt leading, ragged. */
const FACES: FeatureFaces = { text: TEXT, sans: SANS };
const FEATURES: FeatureOptions = { boxLead: 12, bodyAlign: 'left', upperLabels: true };
/** Height of a chapter opener's band below the top margin. */
const OPENER_H = 74;
/** Height of the cover artwork (full bleed, 3 mm of bleed each side). */
const COVER_ART_H = 168;

/** The design's own words. `kicker` heads a chapter opener, `partLabel`
 *  a part divider, `tocPart` a part row of the contents. */
const WORDING: Record<LatinLang, { book: string; kicker: string; partLabel: string; tocPart: string }> = {
  en: { book: 'The Postext Guide', kicker: 'Chapter {chapterNumber} · {partTitle}', partLabel: 'Part', tocPart: 'Part {number} · {titleText}' },
  es: { book: 'Guía de Postext', kicker: 'Capítulo {chapterNumber} · {partTitle}', partLabel: 'Parte', tocPart: 'Parte {number} · {titleText}' },
  ca: { book: 'Guia de Postext', kicker: 'Capítol {chapterNumber} · {partTitle}', partLabel: 'Part', tocPart: 'Part {number} · {titleText}' },
  'pt-BR': { book: 'Guia do Postext', kicker: 'Capítulo {chapterNumber} · {partTitle}', partLabel: 'Parte', tocPart: 'Parte {number} · {titleText}' },
  fr: { book: 'Guide de Postext', kicker: 'Chapitre {chapterNumber} · {partTitle}', partLabel: 'Partie', tocPart: 'Partie {number} · {titleText}' },
  de: { book: 'Postext-Leitfaden', kicker: 'Kapitel {chapterNumber} · {partTitle}', partLabel: 'Teil', tocPart: 'Teil {number} · {titleText}' },
  it: { book: 'Guida di Postext', kicker: 'Capitolo {chapterNumber} · {partTitle}', partLabel: 'Parte', tocPart: 'Parte {number} · {titleText}' },
  el: { book: 'Ο οδηγός του Postext', kicker: 'Κεφάλαιο {chapterNumber} · {partTitle}', partLabel: 'Μέρος', tocPart: 'Μέρος {number} · {titleText}' },
  ru: { book: 'Руководство по Postext', kicker: 'Глава {chapterNumber} · {partTitle}', partLabel: 'Часть', tocPart: 'Часть {number} · {titleText}' },
};

/** How a small label is set: in capitals, spaced out (`tracking` in points). */
function label(tracking: number): Pick<TextOpts, 'upper' | 'tracking'> {
  return { upper: true, tracking };
}

function coverDesign() {
  return {
    enabled: true,
    minHeight: mm(PAGE_H),
    slot: slot(
      box('coverBg', 'night', { anchor: at('bleed', 'top-left') }),
      image('coverArt', GUIDE_COVER_RESOURCE_ID, { anchor: at('bleed', 'top-left'), width: PAGE_W + 6, height: COVER_ART_H }),
      text('coverKicker', '{attr.kicker}', {
        anchor: at('page', 'top-left'), offset: [M_OUTER, COVER_ART_H + 2], width: TEXT_W,
        size: 9, weight: 600, color: 'gilt', ...label(2.6),
      }),
      text('coverTitle', '{title}', {
        anchor: at('#coverKicker', 'below'), offset: [0, 3], width: TEXT_W,
        size: 88, family: DISPLAY, weight: 700, color: 'white', lineHeight: 0.95,
      }),
      rule('coverRule', 'gilt', { anchor: at('#coverTitle', 'below'), offset: [0, 5], width: 34, thickness: 2 }),
      text('coverSubtitle', '{subtitle}', {
        anchor: at('#coverRule', 'below'), offset: [0, 5], width: 140,
        size: 17, family: TEXT, italic: true, color: 'white', lineHeight: 1.25,
      }),
      text('coverPublisher', '{attr.publisher}', {
        anchor: at('page', 'bottom-left'), offset: [M_OUTER, -14], width: TEXT_W,
        size: 7.5, color: 'mist', ...label(1.6),
      }),
    ),
  };
}

/** The back cover, the last verso: the night of the front, the three part
 *  colours as bands, the name, a few lines on the engine and, at the foot,
 *  where to find it and its licence. */
function backCoverDesign() {
  const y = 62;
  const band = (id: string, color: 'main-color' | 'gilt' | 'teal' | 'vermilion', k: number) =>
    box(id, color, { anchor: at('page', 'top-left'), offset: [M_OUTER + k * 14, y], width: 12, height: 2.5 });
  return {
    enabled: true,
    minHeight: mm(PAGE_H),
    slot: slot(
      box('backBg', 'night', { anchor: at('bleed', 'top-left') }),
      band('backBandFoundations', 'main-color', 0),
      band('backBandCraft', 'gilt', 1),
      band('backBandBeyond', 'teal', 2),
      band('backBandPractice', 'vermilion', 3),
      text('backTitle', '{attr.book}', {
        anchor: at('page', 'top-left'), offset: [M_OUTER, y + 12], width: TEXT_W,
        size: 44, family: DISPLAY, weight: 700, color: 'white', lineHeight: 1,
      }),
      text('backBlurb', '{attr.blurb}', {
        anchor: at('#backTitle', 'below'), offset: [0, 9], width: 128,
        size: 14, family: TEXT, italic: true, color: 'white', lineHeight: 1.4,
      }),
      rule('backRule', 'gilt', { anchor: at('#backBlurb', 'below'), offset: [0, 9], width: 34, thickness: 2 }),
      text('backSite', 'postext.dev · github.com/drnachio/postext', {
        anchor: at('page', 'bottom-left'), offset: [M_OUTER, -22], width: TEXT_W,
        size: 9, weight: 600, color: 'gilt', ...label(1.6),
      }),
      text('backLicence', '{attr.licence}', {
        anchor: at('page', 'bottom-left'), offset: [M_OUTER, -14], width: TEXT_W,
        size: 7.5, color: 'mist', ...label(1.6),
      }),
    ),
  };
}

/** Contents and other unnumbered front pages: a thin part-colour stripe at
 *  the head of the page, the title and a short rule. */
function frontOpener() {
  return {
    enabled: true,
    minHeight: mm(30),
    slot: slot(
      box('frontStripe', 'band', { anchor: at('bleed', 'top-left'), height: 5 }),
      text('frontTitle', '{titleText}', {
        anchor: at('container', 'top-left'), offset: [0, 2], width: TEXT_W,
        size: 34, family: DISPLAY, weight: 700, lineHeight: 1.05,
      }),
      rule('frontRule', 'band', { anchor: at('#frontTitle', 'below'), offset: [0, 5], width: 34, thickness: 2 }),
    ),
  };
}

/** A chapter opener: a full-bleed band in the part colour holding the
 *  chapter kicker, the title and the chapter's lead (`lead` attribute), with
 *  the chapter number set large at the outer edge. */
function chapterOpener(lang: LatinLang) {
  return {
    enabled: true,
    minHeight: mm(OPENER_H + 6),
    slot: slot(
      ...openerBand(3 + M_TOP + OPENER_H, 'openerLead', 14),
      text('openerNumber', '{chapterNumber}', {
        anchor: at('container', 'top-right'), offset: [0, -6], width: 60,
        size: 118, family: DISPLAY, weight: 800, color: 'white', align: 'right', lineHeight: 1,
      }),
      text('openerKicker', WORDING[lang].kicker, {
        anchor: at('container', 'top-left'), offset: [0, 4], width: 110,
        size: 8.5, weight: 600, color: 'white', ...label(2.2), overflow: 'ellipsis-end',
      }),
      rule('openerRule', 'white', { anchor: at('#openerKicker', 'below'), offset: [0, 3.5], width: 22, thickness: 1.5 }),
      text('openerTitle', '{titleText}', {
        anchor: at('#openerRule', 'below'), offset: [0, 5], width: 120,
        size: 32, family: DISPLAY, weight: 700, color: 'white', lineHeight: 1.04,
      }),
      text('openerLead', '{attr.lead}', {
        anchor: at('#openerTitle', 'below'), offset: [0, 5], width: TEXT_W - 22,
        size: 10.5, family: TEXT, italic: true, color: 'white', lineHeight: 1.36, hyphenate: true,
      }),
    ),
  };
}

function partDesign(lang: LatinLang) {
  return slot(
    box('partBg', 'band', { anchor: at('bleed', 'top-left') }),
    box('partNight', 'ink', { anchor: at('bleed', 'bottom-left'), height: 60 }),
    text('partLabel', WORDING[lang].partLabel, {
      anchor: at('page', 'top-left'), offset: [M_OUTER, 46], width: TEXT_W,
      size: 10, weight: 600, color: 'white', upper: true, tracking: 3,
    }),
    // The number as the markup writes it (I, II, III), in Fraunces.
    text('partNumber', '{number}', {
      anchor: at('#partLabel', 'below'), offset: [0, 1], width: TEXT_W,
      size: 150, family: DISPLAY, weight: 800, color: 'white', lineHeight: 1,
    }),
    rule('partRule', 'white', { anchor: at('#partNumber', 'below'), offset: [0, 4], width: 34, thickness: 2 }),
    text('partTitle', '{titleText}', {
      anchor: at('#partRule', 'below'), offset: [0, 6], width: TEXT_W,
      size: 42, family: DISPLAY, weight: 700, color: 'white', lineHeight: 1.02,
    }),
    text('partBook', WORDING[lang].book, {
      anchor: at('page', 'bottom-left'), offset: [M_OUTER, -24], width: TEXT_W,
      size: 8, weight: 600, color: 'mist', ...label(2),
    }),
  );
}

/** Verso: folio and the book; recto: the chapter and folio. */
function runningHeads(lang: LatinLang) {
  const y = M_TOP - 12;
  const common = { pages: 'body' as const, size: 7.5, color: 'muted' as const, upper: true, tracking: 1.4, overflow: 'ellipsis-end' as const };
  return slot(
    // The blank verso that faces a part divider is set in the part's own
    // colour (a blank parity page before a part page already takes its
    // palette), so the divider opens as a spread. Parts break `always-odd`
    // and chapters open on versos, so the only blank versos in the book
    // are those.
    box('partFacing', 'band', { anchor: at('bleed', 'top-left'), parity: 'even', pages: 'blank' }),
    text('folioEven', '{pageNumber}', { ...common, anchor: at('page', 'top-left'), offset: [M_OUTER, y], parity: 'even', weight: 700, color: 'band', size: 8.5, tracking: 0 }),
    text('bookEven', WORDING[lang].book, { ...common, anchor: at('page', 'top-left'), offset: [M_OUTER + 10, y], width: 110, parity: 'even' }),
    text('chapterOdd', '{chapterTitle}', { ...common, anchor: at('page', 'top-right'), offset: [-(M_OUTER + 10), y], width: 110, parity: 'odd', align: 'right' }),
    text('folioOdd', '{pageNumber}', { ...common, anchor: at('page', 'top-right'), offset: [-M_OUTER, y], parity: 'odd', weight: 700, color: 'band', size: 8.5, tracking: 0, align: 'right' }),
    rule('headRuleEven', 'rule', { anchor: at('page', 'top-left'), offset: [M_OUTER, y + 5.5], width: TEXT_W, thickness: 0.5, parity: 'even', pages: 'body' }),
    rule('headRuleOdd', 'rule', { anchor: at('page', 'top-left'), offset: [M_INNER, y + 5.5], width: TEXT_W, thickness: 0.5, parity: 'odd', pages: 'body' }),
  );
}

function openerFooter() {
  return slot(
    text('folioOpener', '{pageNumber}', {
      anchor: at('page', 'bottom'), offset: [0, -(M_BOTTOM - 10)], width: 30, pages: 'opener',
      size: 8.5, weight: 700, color: 'band', align: 'center',
    }),
  );
}

function headingStyles(lang: LatinLang): HeadingStyleConfig[] {
  const empty = slot();
  const contents: HeadingStyleConfig = {
    // The contents opens on the back of the cover, a spread of two pages
    // with the colophon at its foot.
    id: 'contents', name: 'Contents', numbered: false, toc: false, span: 'page',
    breakBefore: { enabled: true, parity: 'even' },
    advancedDesign: frontOpener(),
    layout: { layoutType: 'single' },
  };
  return [
    {
      id: 'cover', name: 'Cover', numbered: false, toc: false, span: 'page',
      breakBefore: { enabled: true, parity: 'odd' },
      advancedDesign: coverDesign(),
      header: empty, footer: empty,
      layout: { layoutType: 'single' },
      margins: { top: mm(PAGE_H - 96), bottom: mm(M_BOTTOM), left: mm(M_INNER), right: mm(PAGE_W - M_INNER - 110) },
    },
    contents,
    // The index at the back, in two columns under the contents page's design.
    indexHeadingStyle(contents, FEATURE_NAMES[lang].index, GUTTER),
    {
      // The last page, always a verso: Folio turns it as the back cover.
      id: 'back', name: 'Back cover', numbered: false, toc: false, span: 'page',
      breakBefore: { enabled: true, parity: 'even' },
      advancedDesign: backCoverDesign(),
      header: empty, footer: empty,
      layout: { layoutType: 'single' },
    },
  ];
}

/** The colophon's type, set as a box at the foot of the contents. */
const COLOPHON_TYPE: ParagraphStyleConfig = { id: 'colophon', name: 'Colophon', fontFamily: SANS, fontSize: pt(7.5), lineHeight: pt(11), textAlign: 'left', firstLineIndent: mm(0), spaceBetween: pt(5), color: col('muted'), boldColor: col('ink') };

function paragraphStyles(): ParagraphStyleConfig[] {
  return [
    { id: 'standfirst', name: 'Standfirst', fontFamily: TEXT, fontSize: pt(12), lineHeight: pt(17), textAlign: 'left', firstLineIndent: mm(0), spaceBetween: pt(6), marginBottom: pt(6), color: col('ink'), boldColor: col('band'), hyphenation: false },
    { id: 'signature', name: 'Signature', fontFamily: SANS, fontSize: pt(8), lineHeight: pt(11), textAlign: 'right', firstLineIndent: mm(0), marginTop: pt(4), color: col('muted') },
  ];
}

/** Names and titles of the callout styles. */
const CALLOUT_WORDS: Record<LatinLang, { try: [string, string]; note: [string, string]; quote: string; figures: [string, string] }> = {
  en: { try: ['Try it', 'Try it in the Sandbox'], note: ['Technical note', 'Technical note'], quote: 'Pull quote', figures: ['Key figures', 'In figures'] },
  es: { try: ['Pruébalo', 'Pruébalo en el Sandbox'], note: ['Nota técnica', 'Nota técnica'], quote: 'Cita destacada', figures: ['Cifras', 'En cifras'] },
  ca: { try: ['Prova-ho', 'Prova-ho al Sandbox'], note: ['Nota tècnica', 'Nota tècnica'], quote: 'Cita destacada', figures: ['Xifres', 'En xifres'] },
  'pt-BR': { try: ['Experimente', 'Experimente no Sandbox'], note: ['Nota técnica', 'Nota técnica'], quote: 'Citação em destaque', figures: ['Números', 'Em números'] },
  fr: { try: ['Essayez', 'Essayez-le dans le Sandbox'], note: ['Note technique', 'Note technique'], quote: 'Citation en exergue', figures: ['Chiffres clés', 'En chiffres'] },
  de: { try: ['Ausprobieren', 'In der Sandbox ausprobieren'], note: ['Technische Anmerkung', 'Technische Anmerkung'], quote: 'Herausgestelltes Zitat', figures: ['Kennzahlen', 'In Zahlen'] },
  it: { try: ['Provalo', 'Provalo nella Sandbox'], note: ['Nota tecnica', 'Nota tecnica'], quote: 'Citazione in evidenza', figures: ['Numeri', 'In cifre'] },
  el: { try: ['Δοκιμάστε', 'Δοκιμάστε το στο Sandbox'], note: ['Τεχνική σημείωση', 'Τεχνική σημείωση'], quote: 'Απόσπασμα σε προβολή', figures: ['Αριθμοί', 'Σε αριθμούς'] },
  ru: { try: ['Попробуйте', 'Попробуйте в Sandbox'], note: ['Техническое примечание', 'Техническое примечание'], quote: 'Цитата на врезке', figures: ['Цифры', 'В цифрах'] },
};

function calloutStyles(lang: LatinLang): CalloutStyleConfig[] {
  const words = CALLOUT_WORDS[lang];
  const label = { fontFamily: SANS, fontSize: pt(7.5), fontWeight: 700, textTransform: 'uppercase' as const, letterSpacing: pt(1.6) };
  const sansBody = {
    fontFamily: SANS, fontSize: pt(8.3), lineHeight: pt(12), color: col('ink'), boldColor: col('ink'),
    textAlign: 'left' as const, hyphenation: false, paragraphSpacing: true, firstLineIndent: mm(0),
  };
  return [
    {
      // "Try it in the Sandbox": a hands-on step next to the prose.
      id: 'try', name: words.try[0], title: words.try[1],
      span: 'column', placement: 'here',
      backgroundEnabled: true, background: col('tint'), border: { enabled: false }, borderRadius: mm(1.2),
      padding: { top: mm(3), right: mm(3.5), bottom: mm(2.6), left: mm(4.5) },
      stripe: { enabled: true, side: 'left', width: pt(3), color: col('band') },
      icon: { kind: 'none' },
      titleStyle: { ...label, color: col('band'), gap: mm(1.6) },
      body: sansBody,
      lists: { color: col('band') },
      marginTop: pt(4), marginBottom: pt(9), keepTogether: true,
    },
    {
      // A technical aside: the fine print of a feature.
      id: 'note', name: words.note[0], title: words.note[1],
      span: 'column', placement: 'here',
      backgroundEnabled: true, background: col('panel'), border: { enabled: false }, borderRadius: mm(1.2),
      padding: { top: mm(3), right: mm(3.5), bottom: mm(2.6), left: mm(3.5) },
      icon: { kind: 'none' },
      titleStyle: { ...label, color: col('main-color'), gap: mm(1.6) },
      body: sansBody,
      lists: { color: col('main-color') },
      marginTop: pt(4), marginBottom: pt(9), keepTogether: true,
    },
    {
      // Pull quote: display italic in the part colour, the text hung to the
      // right of a large opening quotation mark, as in a magazine.
      id: 'quote', name: words.quote,
      span: 'column', placement: 'here',
      backgroundEnabled: false, border: { enabled: false }, borderRadius: mm(0),
      // The glyph is centred in its 22 mm square, about 5.8 mm in from the
      // square's edge: the negative left padding sets the mark flush with
      // the column's text, and the gap leaves it clear of the quote.
      padding: { top: mm(1), right: mm(0), bottom: mm(2.4), left: mm(-5.8) },
      icon: { kind: 'glyph', glyph: '“', fontFamily: DISPLAY, fontWeight: 800, size: mm(22), color: col('band'), align: 'top', position: 'inline' },
      titleStyle: { gap: mm(-1.5) },
      body: {
        fontFamily: DISPLAY, fontSize: pt(14.5), lineHeight: pt(18.5), color: col('band'), boldColor: col('ink'),
        italicColor: col('band'), textAlign: 'left', hyphenation: false, paragraphSpacing: false, firstLineIndent: mm(0),
      },
      marginTop: pt(6), marginBottom: pt(10), keepTogether: true,
    },
    {
      // Key figures: a dark page-wide panel set in balanced columns.
      id: 'figures', name: words.figures[0], title: words.figures[1],
      span: 'page', placement: 'here',
      backgroundEnabled: true, background: col('ink'), border: { enabled: false }, borderRadius: mm(0),
      padding: { top: mm(4), right: mm(6), bottom: mm(3.5), left: mm(6) },
      icon: { kind: 'none' }, columnGap: mm(8),
      titleStyle: { ...label, color: col('gilt'), gap: mm(3) },
      body: {
        fontFamily: SANS, fontSize: pt(8.3), lineHeight: pt(12), color: col('mist'), boldColor: col('white'),
        textAlign: 'left', hyphenation: false, paragraphSpacing: true, firstLineIndent: mm(0),
      },
      marginTop: pt(4), marginBottom: pt(8), keepTogether: true,
    },
  ];
}

function toc(lang: LatinLang) {
  return {
    levels: [{
      level: 1, fontFamily: DISPLAY, fontSize: pt(12), lineHeight: pt(15), fontWeight: 600, color: col('ink'),
      numberWidth: mm(11), numberGap: mm(2), numberFontFamily: SANS, numberFontSize: pt(9), numberColor: col('band'), marginTop: pt(5),
    }],
    unnumbered: { fontFamily: TEXT, fontWeight: 400, italic: true, color: col('ink') },
    pageNumber: { fontFamily: SANS, fontSize: pt(9), fontWeight: 700, color: col('ink'), width: mm(10) },
    leader: { enabled: true, char: '.', gap: mm(1.5) },
    // A part's row stays on the page of its chapters.
    groups: { keepTogether: true },
    subtitle: { enabled: true, attr: 'summary', fontFamily: TEXT, fontSize: pt(8), italic: true, color: col('muted'), indent: mm(13) },
    parts: {
      enabled: true, height: pt(18), marginTop: pt(18), marginBottom: pt(2),
      design: slot(
        box('tocPartBand', 'band', { anchor: at('container', 'left'), width: 8, height: 8 }),
        text('tocPart', WORDING[lang].tocPart, {
          anchor: at('#tocPartBand', 'right-of'), offset: [3, 0], width: 150,
          size: 9, weight: 700, color: 'band', ...label(2),
        }),
      ),
    },
  };
}

/** The faces of the Greek (#1730) and Russian (#1747) editions: none of
 *  the brand's faces has Greek, and Fraunces and Bricolage Grotesque have
 *  no Cyrillic, so each is replaced by a Google face with the `greek`,
 *  `cyrillic` and `cyrillic-ext` subsets, in the same role: a display
 *  serif, a book serif, a neutral
 *  sans, a sans of character for the section headings and a monospace. */
export const WIDE_FACES: Readonly<Record<string, string>> = {
  [DISPLAY]: 'Noto Serif Display',
  [TEXT]: 'Literata',
  [SANS]: 'Inter',
  [HEAD]: 'Commissioner',
  [CODE]: 'JetBrains Mono',
};

/** `value` with every family named in `faces` replaced, at any depth: the
 *  design's faces are constants written into every part of it. */
function withFaces<T>(value: T, faces: Readonly<Record<string, string>>): T {
  if (typeof value === 'string') return (faces[value] ?? value) as T;
  if (Array.isArray(value)) return value.map((v) => withFaces(v, faces)) as T;
  if (value && typeof value === 'object') {
    const out: Record<string, unknown> = {};
    for (const [k, v] of Object.entries(value)) out[k] = withFaces(v, faces);
    return out as T;
  }
  return value;
}

/** The Postext guide's configuration for `locale`: the English, Spanish,
 *  Catalan, Brazilian Portuguese, French, German, Italian, Greek, Russian, Chinese, Arabic or Japanese edition (any Chinese tag reads the
 *  Chinese one and any Japanese tag the Japanese one, both set vertically;
 *  any Arabic tag the Arabic one, set right to left). The Greek and
 *  Russian editions are the Latin design in faces with their letters
 *  ({@link WIDE_FACES}). */
export function createPostextGuideConfig(locale = 'en'): PostextConfig {
  const lang = guideLang(locale);
  if (lang === 'zh-Hans') return createChineseGuideConfig();
  if (lang === 'ar') return createArabicGuideConfig();
  if (lang === 'ja') return createJapaneseGuideConfig();
  const config = createLatinGuideConfig(lang);
  return lang === 'el' || lang === 'ru' ? wideFaces(config) : config;
}

/** The comic lettering of the Greek and Russian editions: Comic Neue and
 *  Bangers, the Latin editions' faces, carry Latin only, and the strip of
 *  chapter 10 came out in empty boxes.
 *  Comic Relief is a Comic Neue of the same hand with Greek and Cyrillic;
 *  the sound effect takes Playpen Sans, a marker hand with both in a bold
 *  (the Arabic edition's Playpen Sans Arabic is the same family). */
export const WIDE_COMIC_FACES = { lettering: 'Comic Relief', sfx: 'Playpen Sans' } as const;

/** The Greek and Russian editions' faces over the Latin design. The cover's title and
 *  the back cover's, the brand's name in Latin letters, keep Fraunces, as
 *  the front cover does in the Arabic edition. */
function wideFaces(config: PostextConfig): PostextConfig {
  const wide = withFaces(config, WIDE_FACES);
  for (const [styleId, elementId] of [['cover', 'coverTitle'], ['back', 'backTitle']] as const) {
    const style = wide.headingStyles?.find((s) => s.id === styleId);
    const title = style?.advancedDesign?.slot?.elements.find((element) => element.id === elementId);
    if (title && title.kind === 'text') title.fontFamily = DISPLAY;
  }
  wide.comics = {
    ...wide.comics,
    lettering: { ...wide.comics?.lettering, fontFamily: WIDE_COMIC_FACES.lettering },
    balloonStyles: [...(wide.comics?.balloonStyles ?? []).filter((s) => s.id !== 'sfx'), { id: 'sfx', fontFamily: WIDE_COMIC_FACES.sfx }],
  };
  return wide;
}

function createLatinGuideConfig(lang: LatinLang): PostextConfig {
  return {
    locale: lang === 'en' ? 'en-us' : lang,
    page: {
      sizePreset: '21x28', width: mm(PAGE_W), height: mm(PAGE_H),
      margins: { top: mm(M_TOP), bottom: mm(M_BOTTOM), left: mm(M_INNER), right: mm(M_OUTER), mirror: true },
      pageNumbering: { format: 'decimal', startAt: 1 },
    },
    layout: { layoutType: 'double', gutterWidth: mm(GUTTER) },
    bodyText: {
      fontFamily: TEXT, fontSize: pt(9.4), lineHeight: pt(13.6), textAlign: 'justify',
      firstLineIndent: mm(4), indentAfterHeading: false, paragraphSpacing: false,
      color: col('ink'), boldColor: col('ink'), italicColor: col('ink'),
      referenceColor: col('band'), referenceBold: true, referenceItalic: false,
      // Brazilian Portuguese hyphenates with the engine's Portuguese
      // patterns; Greek with the monotonic `el` dictionary; Russian with `ru`.
      hyphenation: { enabled: true, locale: lang === 'en' ? 'en-us' : lang === 'pt-BR' ? 'pt' : lang },
      avoidWidows: true, avoidOrphans: true, avoidRunts: true, optimalLineBreaking: true,
    },
    headings: {
      fontFamily: DISPLAY, color: col('ink'), keepWithNext: true,
      levels: [
        {
          // Chapters open on a verso, across from their first recto.
          level: 1, fontSize: pt(28), lineHeight: pt(32), fontWeight: 700, span: 'page',
          breakBefore: { enabled: true, parity: 'even' }, numberingTemplate: '{1}',
          advancedDesign: chapterOpener(lang),
        },
        {
          level: 2, fontFamily: HEAD, fontSize: pt(13.5), lineHeight: pt(17), fontWeight: 700, color: col('band'),
          numberingTemplate: '', marginTop: pt(18), marginBottom: pt(5),
        },
        {
          level: 3, fontFamily: HEAD, fontSize: pt(10), lineHeight: pt(13.6), fontWeight: 700, color: col('band'),
          numberingTemplate: '', marginTop: pt(12), marginBottom: pt(3),
        },
        {
          level: 4, fontFamily: HEAD, fontSize: pt(9.4), lineHeight: pt(13.6), fontWeight: 600, color: col('band'),
          numberingTemplate: '', marginTop: pt(10), marginBottom: pt(2),
        },
      ],
    },
    headingStyles: headingStyles(lang),
    paragraphStyles: [...paragraphStyles(), ...guideCoverStyles({ text: TEXT, sans: SANS })],
    calloutStyles: [...calloutStyles(lang), colophonCallout(COLOPHON_TYPE), asideCallout(FACES, FEATURES, FEATURE_NAMES[lang].aside), ...exerciseCallouts(FACES, FEATURES, FEATURE_NAMES[lang]), ...sheetCallouts(FACES, FEATURES, FEATURE_NAMES[lang])],
    exerciseStyles: guideExerciseStyles(FACES, FEATURE_NAMES[lang]),
    chipStyles: guideChipStyles(FACES, FEATURE_NAMES[lang]),
    markStyles: guideMarkStyles(FEATURE_NAMES[lang]),
    pageTemplates: [sheetTemplate(FEATURE_NAMES[lang].sheet, 79.8)],
    parts: {
      // A part opens on a recto facing a verso in its colour: `always-odd` lays one
      // blank leaf before it (the coloured verso) and pads a white recto first
      // when the chapter before ends on a verso. Its first chapter opens on
      // the back of the divider, a verso.
      breakBefore: { parity: 'always-odd' },
      breakAfter: { enabled: true, parity: 'even' },
      margins: { top: mm(160), bottom: mm(70), left: mm(M_INNER), right: mm(M_OUTER + 40) },
      design: partDesign(lang),
      bodyStyle: {
        fontFamily: TEXT, fontSize: pt(11), lineHeight: pt(16), color: col('white'), textAlign: 'left',
        numberColor: col('white'), bulletColor: col('white'),
        // Numbers on the margin the label, number and title hang from.
        orderedLists: { numberFormat: 'arabic', separator: '', gap: mm(3), indent: mm(0), fontFamily: SANS, numberFontSize: pt(9), itemSpacing: pt(2) },
      },
    },
    toc: toc(lang),
    // A web link prints its short address and a QR code in a note at the
    // foot of the column (a vertical edition prints the address alone); the
    // HTML view reads on screen, where the link is followed, and adds none.
    // On screen (HTML, EPUB, SCORM) a link is set in the band colour and
    // underlined; on paper it keeps its note (#1402).
    links: { print: 'notes', show: 'both', urlDisplay: 'short', style: { color: col('band'), underline: 'solid' } },
    // On screen the book reads as one scroll: no section dividers (the parts
    // still colour their chapters), and a link prints nothing more.
    htmlViewer: { overrides: { parts: { page: false }, links: { print: 'none' } } },
    // The two pages of a part divider are one sheet in the part's colour: the
    // Canvas shows a spread with its pages joined.
    canvasViewer: { pageGap: 0 },
    folio: GUIDE_FOLIO,
    production: guideProduction(lang),
    cover: guideCover(),
    header: runningHeads(lang),
    footer: openerFooter(),
    captionStyle: {
      fontFamily: SANS, fontSize: pt(7.4), color: col('ink'), align: 'left', gap: mm(1.8),
      labelBold: true, labelColor: col('band'), descriptionItalic: false,
      note: { fontSize: pt(6.4), color: col('muted'), italic: false, gap: mm(0.6) },
    },
    tableStyle: {
      bodyFontFamily: SANS, bodyFontSize: pt(7.8), bodyColor: col('ink'),
      headerFontFamily: SANS, headerFontSize: pt(7.6), headerBold: true, headerColor: col('white'),
      headerBackgroundEnabled: true, headerBackground: col('ink'),
      borderColor: col('rule'), borderWidth: pt(0.5), cellPadding: mm(1.1), rules: 'horizontal',
    },
    codeStyle: guideCodeStyle(),
    // One grid line above and below a list: the engine's 1.5 em is a hair
    // over a line at this size, which the snap back onto the grid rounds up
    // to two lines after every list (#1594).
    unorderedLists: { bulletChar: '•', color: col('band'), marginTop: pt(13.6), marginBottom: pt(13.6) },
    orderedLists: { color: col('band'), marginTop: pt(13.6), marginBottom: pt(13.6) },
    colorPalette: colorPalette(lang),
    // The guide's name in the running heads and its site on the back cover
    // are form, not content (#849).
    checks: { contentInConfig: { allow: [WORDING[lang].book, 'postext.dev · github.com/drnachio/postext'] } },
    resourceTypes: defaultResourceTypes(lang),
    pdfGeneration: { outlines: true },
  };
}
