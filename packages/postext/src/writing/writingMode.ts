/**
 * Glyph orientation in vertical text (`layout.writingMode: 'vertical-rl'`),
 * one helper shared by every renderer, so the canvas, the PDF and the HTML
 * output turn the same characters the same way.
 *
 * The flow of a vertical page is laid out as horizontal lines in a frame
 * turned a quarter turn clockwise (`VDTPage.flow`). Text painted there
 * "as is" comes out turned 90° clockwise — which is right for Latin words
 * and long numbers (sideways, UAX #50 `R`) and wrong for Chinese
 * characters, which stand upright, each in its own 1 em cell, turned back
 * about the cell's centre. Punctuation takes the font's vertical form
 * (OpenType `vert`) when a renderer can get it, else a fallback.
 *
 * Classes follow Unicode's `Vertical_Orientation` (UAX #50, data 18.0),
 * with the Chinese rules on top (clreq Appendix A, GB/T 15834—2011 §5.2):
 * - pause and stop marks (、。，．！？) are never turned. A Simplified
 *   (mainland) font sets them in the upper right of the cell through
 *   `vert` (、。，． in the top-right corner, ！？：； in the right half);
 *   Taiwan and Hong Kong fonts centre them and have no such form (their
 *   U+FE10–FE16 are the mainland shapes, so the vertical presentation
 *   forms must not be substituted there), and leave ：； upright too.
 *   Japanese text (the `japan` region) sets 、。，． in the corner as the
 *   mainland does, ！？ upright in the centre of the cell (JLReq §3.1.10;
 *   a Japanese font has no vertical form for them) and turns ：； (UAX #50
 *   `Tr`, the vertical form of JIS X 4051).
 * - brackets and quotes take the vertical form, which is the horizontal
 *   glyph turned about the em box's centre when the font gives none;
 *   “ ” ‘ ’ in mainland text read as the corner brackets 『』「」
 *   (UAX #50 §3.2.4, the Hans vertical convention). Japanese “ ” are
 *   horizontal marks: vertical text sets 〝 〟 in their place (JLReq
 *   §3.1.1; ja-typography §5), whose vertical forms Japanese fonts have
 *   where they have none for “ ”; ‘ ’ keep their own.
 * - small kana (ぁ っ ゃ ァ ッ ㇰ…, UAX #50 `Tu`) take their vertical form in
 *   Japanese text, which sits up and to the right of the horizontal one
 *   (JLReq §2.1.2), or move there without one; Chinese text leaves every
 *   `Tu` character upright as it is.
 * - dashes, ellipses, the wave dash and the interpunct are turned about
 *   the em box's centre (Noto CJK gives —— a vertical form only with
 *   `fwid`): a dash is stretched to fill its cell. The mainland interpunct
 *   takes half a cell (clreq §5.1), the Taiwan, Hong Kong and Japanese
 *   one a whole cell (JLReq §3.1.2: ・ is a full em).
 * - an apostrophe or an interpunct inside a Latin word ("don’t", "l·l")
 *   runs sideways with the word, as the composer keeps it in the word.
 *
 * The measurer and every renderer read the same runs ({@link
 * verticalRuns}): what stands in a cell advances its cell (one em, half an
 * em for the mainland interpunct), what runs sideways its horizontal width.
 * Japanese text also sets a pair of exclamation and question marks (!! !?
 * ?! ?? and ！！ ！？ ？！ ？？) side by side in one cell (JLReq §3.1.10).
 */

import type { CjkRegion } from '../types.js';
import { cjkClassOf, isWordInnerMark } from '../measure/cjk/cjkClasses.js';

/** How a character is set in a vertical line.
 *  - `upright`: standing, centred in its cell (Han, kana, hangul,
 *    fullwidth letters, and the pause marks of Taiwan and Hong Kong).
 *  - `sideways`: turned 90° clockwise with the run it belongs to, keeping
 *    its horizontal advance (Latin, digits, most symbols).
 *  - `rotate`: turned 90° clockwise about the centre of its em box, in a
 *    cell of its own (dashes, ellipses, the interpunct).
 *  - `alternate`: the font's vertical form (`vert`); without one, the
 *    `fallback`: `rotate` (brackets, quotes) or `corner` (a mainland
 *    pause or stop mark moved to the top-right quadrant of its cell).
 *  - `tcy`: tate-chu-yoko (縱中橫): a short number (`cjk.uprightDigits`)
 *    or a `:tcy[…]` run set side by side in one upright cell, squeezed
 *    across when wider than the cell. */
export type VerticalOrientationKind = 'upright' | 'sideways' | 'rotate' | 'alternate' | 'tcy';

export interface VerticalGlyph {
  orient: VerticalOrientationKind;
  /** `alternate` only: what a renderer without the font's vertical forms
   *  does instead: turn the glyph (`rotate`), or move the upright glyph by
   *  `offset` in its cell (`corner`: a mainland pause mark to the top
   *  right, a Japanese small kana up and to the right). */
  fallback?: 'rotate' | 'corner';
  /** The character a fallback paints instead of this one (“ → 『 in
   *  mainland text: the Hans vertical quote is the corner bracket). */
  substitute?: string;
  /** The text every renderer paints in place of the grapheme (or of the
   *  `tcy` cell's text), before it looks for the font's vertical form:
   *  Japanese “ ” are set as 〝 〟; a Japanese pair of full-width ！？ in one
   *  cell as the half-width !? that fit it. The text read and copied stays
   *  the grapheme. Absent outside the `japan` region. */
  paintAs?: string;
  /** `rotate`: stretch the turned glyph along the line to fill its cell
   *  (a dash narrower than its em). */
  stretch?: boolean;
  /** `corner` fallback: where the upright glyph moves in its cell, in ems
   *  (`x` across the column, to the right; `y` along it, negative up).
   *  {@link CORNER_OFFSET_EM} when absent. */
  offset?: { x: number; y: number };
}

/** Unicode `Vertical_Orientation` (UAX #50): `U` upright, `R` rotated,
 *  `Tu` / `Tr` a vertical glyph, else upright / rotated. */
export type UaxVerticalOrientation = 'U' | 'R' | 'Tu' | 'Tr';

// VerticalOrientation-18.0.0.txt, the ranges that are not `R`, merged:
// [first, last, class] with 1 = U, 2 = Tu, 3 = Tr. Everything else is R.
const VO_RANGES: readonly number[] = [
  0xA7,0xA7,1, 0xA9,0xA9,1, 0xAE,0xAE,1, 0xB1,0xB1,1, 0xBC,0xBE,1, 0xD7,0xD7,1, 0xF7,0xF7,1, 0x2EA,0x2EB,1,
  0x1100,0x11FF,1, 0x1401,0x167F,1, 0x18B0,0x18FF,1, 0x2016,0x2016,1, 0x2018,0x2019,3, 0x201C,0x201D,3,
  0x2020,0x2021,1, 0x2030,0x2031,1, 0x203B,0x203C,1, 0x2042,0x2042,1, 0x2047,0x2049,1, 0x2051,0x2051,1,
  0x2065,0x2065,1, 0x20DD,0x20E0,1, 0x20E2,0x20E4,1, 0x2100,0x2101,1, 0x2103,0x2109,1, 0x210F,0x210F,1,
  0x2113,0x2114,1, 0x2116,0x2117,1, 0x211E,0x2123,1, 0x2125,0x2125,1, 0x2127,0x2127,1, 0x2129,0x2129,1,
  0x212E,0x212E,1, 0x2135,0x213F,1, 0x2145,0x214A,1, 0x214C,0x214D,1, 0x214F,0x2189,1, 0x218C,0x218F,1,
  0x221E,0x221E,1, 0x2234,0x2235,1, 0x2300,0x2307,1, 0x230C,0x231F,1, 0x2324,0x2328,1, 0x2329,0x232A,3,
  0x232B,0x232B,1, 0x237D,0x239A,1, 0x23BE,0x23CD,1, 0x23CF,0x23CF,1, 0x23D1,0x23DB,1, 0x23E2,0x2422,1,
  0x2424,0x24FF,1, 0x25A0,0x2619,1, 0x2620,0x2767,1, 0x2776,0x2793,1, 0x2B12,0x2B2F,1, 0x2B50,0x2B59,1,
  0x2B97,0x2B97,1, 0x2BB8,0x2BD1,1, 0x2BD3,0x2BEB,1, 0x2BF0,0x2BFF,1, 0x2E50,0x2E51,1, 0x2E80,0x3000,1,
  0x3001,0x3002,2, 0x3003,0x3007,1, 0x3008,0x3011,3, 0x3012,0x3013,1, 0x3014,0x301F,3, 0x3020,0x302F,1,
  0x3030,0x3030,3, 0x3031,0x3040,1, 0x3041,0x3041,2, 0x3042,0x3042,1, 0x3043,0x3043,2, 0x3044,0x3044,1,
  0x3045,0x3045,2, 0x3046,0x3046,1, 0x3047,0x3047,2, 0x3048,0x3048,1, 0x3049,0x3049,2, 0x304A,0x3062,1,
  0x3063,0x3063,2, 0x3064,0x3082,1, 0x3083,0x3083,2, 0x3084,0x3084,1, 0x3085,0x3085,2, 0x3086,0x3086,1,
  0x3087,0x3087,2, 0x3088,0x308D,1, 0x308E,0x308E,2, 0x308F,0x3094,1, 0x3095,0x3096,2, 0x3097,0x309A,1,
  0x309B,0x309C,2, 0x309D,0x309F,1, 0x30A0,0x30A0,3, 0x30A1,0x30A1,2, 0x30A2,0x30A2,1, 0x30A3,0x30A3,2,
  0x30A4,0x30A4,1, 0x30A5,0x30A5,2, 0x30A6,0x30A6,1, 0x30A7,0x30A7,2, 0x30A8,0x30A8,1, 0x30A9,0x30A9,2,
  0x30AA,0x30C2,1, 0x30C3,0x30C3,2, 0x30C4,0x30E2,1, 0x30E3,0x30E3,2, 0x30E4,0x30E4,1, 0x30E5,0x30E5,2,
  0x30E6,0x30E6,1, 0x30E7,0x30E7,2, 0x30E8,0x30ED,1, 0x30EE,0x30EE,2, 0x30EF,0x30F4,1, 0x30F5,0x30F6,2,
  0x30F7,0x30FB,1, 0x30FC,0x30FC,3, 0x30FD,0x3126,1, 0x3127,0x3127,2, 0x3128,0x31B3,1, 0x31B4,0x31B7,2,
  0x31B8,0x31BA,1, 0x31BB,0x31BB,2, 0x31BC,0x31EF,1, 0x31F0,0x31FF,2, 0x3200,0x32FE,1, 0x32FF,0x3357,2,
  0x3358,0x337A,1, 0x337B,0x337F,2, 0x3380,0xA4CF,1, 0xA960,0xA97F,1, 0xAC00,0xD7FF,1, 0xE000,0xFAFF,1,
  0xFE10,0xFE1F,1, 0xFE30,0xFE48,1, 0xFE50,0xFE52,2, 0xFE53,0xFE57,1, 0xFE59,0xFE5E,3, 0xFE5F,0xFE62,1,
  0xFE67,0xFE6F,1, 0xFF01,0xFF01,2, 0xFF02,0xFF07,1, 0xFF08,0xFF09,3, 0xFF0A,0xFF0B,1, 0xFF0C,0xFF0C,2,
  0xFF0E,0xFF0E,2, 0xFF0F,0xFF19,1, 0xFF1A,0xFF1B,3, 0xFF1F,0xFF1F,2, 0xFF20,0xFF3A,1, 0xFF3B,0xFF3B,3,
  0xFF3C,0xFF3C,1, 0xFF3D,0xFF3D,3, 0xFF3E,0xFF3E,1, 0xFF3F,0xFF3F,3, 0xFF40,0xFF5A,1, 0xFF5B,0xFF60,3,
  0xFFE0,0xFFE2,1, 0xFFE3,0xFFE3,3, 0xFFE4,0xFFE7,1, 0xFFF0,0xFFF8,1, 0xFFFC,0xFFFD,1, 0x10980,0x1099F,1,
  0x11580,0x115FF,1, 0x11A00,0x11ABF,1, 0x13000,0x1467F,1, 0x16FE0,0x191DF,1, 0x1AFF0,0x1B131,1,
  0x1B132,0x1B132,2, 0x1B133,0x1B14F,1, 0x1B150,0x1B152,2, 0x1B153,0x1B154,1, 0x1B155,0x1B155,2,
  0x1B156,0x1B163,1, 0x1B164,0x1B168,2, 0x1B169,0x1B2FF,1, 0x1CEC0,0x1CEDC,1, 0x1CEE0,0x1CEF0,1,
  0x1CEFE,0x1CFCF,1, 0x1D000,0x1D1FF,1, 0x1D250,0x1D281,1, 0x1D2E0,0x1D37F,1, 0x1D800,0x1DAAF,1,
  0x1F000,0x1F1FF,1, 0x1F200,0x1F201,2, 0x1F202,0x1F7FF,1, 0x1F900,0x1FAFF,1, 0x20000,0x2FFFD,1,
  0x30000,0x3FFFD,1, 0xF0000,0xFFFFD,1, 0x100000,0x10FFFD,1
];
const VO_CLASS: readonly UaxVerticalOrientation[] = ['R', 'U', 'Tu', 'Tr'];

/** A code point's Unicode `Vertical_Orientation`. */
export function uaxVerticalOrientation(cp: number): UaxVerticalOrientation {
  if (cp >= 0x3380 && cp <= 0xA4CF) return 'U';
  let lo = 0;
  let hi = VO_RANGES.length / 3 - 1;
  while (lo <= hi) {
    const mid = (lo + hi) >> 1;
    const first = VO_RANGES[mid * 3]!;
    if (cp < first) hi = mid - 1;
    else if (cp > VO_RANGES[mid * 3 + 1]!) lo = mid + 1;
    else return VO_CLASS[VO_RANGES[mid * 3 + 2]!]!;
  }
  return 'R';
}

/** Pause and stop marks (标点 of GB/T 15834 §5.2.1): never turned. The
 *  first group sits in the top-right corner of a mainland cell, the second
 *  in the right half, a little above the middle. */
const CORNER_MARKS = new Set(['、', '。', '，', '．', '﹐', '﹑', '﹒']);
const EXCLAIM_MARKS = new Set(['！', '？', '﹖', '﹗']);
const COLON_MARKS = new Set(['：', '；', '﹔', '﹕']);

/** Marks turned about their em box in every CJK region: dashes,
 *  ellipses, the interpunct, connectors and the wave dash. */
const TURNED = new Set([
  '—', '―', '⸺', '⸻', // — ― ⸺ ⸻
  '…', '‥', '⋯', // … ‥ ⋯
  '·', '‧', // · ‧
  '–', // –
  '～', '〜', '〰', // ～ 〜 〰
  '－', // －
]);

/** Dashes stretched to their cell when turned. (The Latin hyphens ‐ ‑ ‒
 *  are Unicode's `R`: sideways with the word they join.) */
const STRETCHED = new Set(['—', '―', '⸺', '⸻', '–', '－']);

const TURNED_RE = new RegExp(`[${[...TURNED].join('')}]`);
const STRETCHED_RE = new RegExp(`[${[...STRETCHED].join('')}]`, 'g');

/** Whether `text` holds a mark a vertical line turns in a cell of its own
 *  (`rotate`: a dash, an ellipsis, an interpunct, a wave dash), which a
 *  browser setting the text vertically advances by its horizontal width. */
export function holdsTurnedMark(text: string): boolean {
  return TURNED_RE.test(text);
}

/** The dashes of `text` a vertical line stretches to fill their cell
 *  (`VerticalGlyph.stretch`), each once. */
export function stretchedDashesOf(text: string): string[] {
  const found = text.match(STRETCHED_RE);
  return found ? [...new Set(found)] : [];
}

/** Mainland vertical quotes: the corner brackets (UAX #50 §3.2.4). */
const HANS_QUOTES: Record<string, string> = {
  '“': '『', // “ → 『
  '”': '』', // ” → 』
  '‘': '「', // ‘ → 「
  '’': '」', // ’ → 」
};

const UPRIGHT: VerticalGlyph = { orient: 'upright' };
const SIDEWAYS: VerticalGlyph = { orient: 'sideways' };
const ROTATE: VerticalGlyph = { orient: 'rotate' };
const ROTATE_STRETCH: VerticalGlyph = { orient: 'rotate', stretch: true };
const ALT_ROTATE: VerticalGlyph = { orient: 'alternate', fallback: 'rotate' };
const ALT_CORNER: VerticalGlyph = { orient: 'alternate', fallback: 'corner' };
const ALT_EXCLAIM: VerticalGlyph = { orient: 'alternate', fallback: 'corner', offset: { x: 0.5, y: -0.08 } };
const ALT_COLON: VerticalGlyph = { orient: 'alternate', fallback: 'corner', offset: { x: 0.52, y: -0.22 } };
const TCY: VerticalGlyph = { orient: 'tcy' };
/** Japanese small kana: the font's vertical form, else moved by
 *  {@link SMALL_KANA_OFFSET_EM}. */
const ALT_SMALL_KANA: VerticalGlyph = { orient: 'alternate', fallback: 'corner', offset: { x: 0.13, y: -0.13 } };
/** Another `Tu` character in Japanese text (the squared words ㍻ ㌀, the
 *  standalone sound marks ゛゜): the font's vertical form, else upright in
 *  the middle of its cell. */
const ALT_UPRIGHT: VerticalGlyph = { orient: 'alternate', fallback: 'corner', offset: { x: 0, y: 0 } };
/** Japanese vertical quotes (JLReq §3.1.1): “ ” are set as 〝 〟. */
const JAPANESE_QUOTES: Record<string, VerticalGlyph> = {
  '“': { orient: 'alternate', fallback: 'rotate', paintAs: '〝' },
  '”': { orient: 'alternate', fallback: 'rotate', paintAs: '〟' },
};

/** The small kana of UAX #50 `Tu` (JLReq cl-11 less ゝゞヽヾ々ー, which are
 *  `U` / `Tr`): hiragana, katakana, the katakana extensions for Ainu
 *  (ㇰ–ㇿ) and the small kana of the Kana Extended blocks. */
const SMALL_KANA_RE = /^[ぁぃぅぇぉっゃゅょゎゕゖァィゥェォッャュョヮヵヶㇰ-ㇿ\u{1B132}\u{1B150}-\u{1B152}\u{1B155}\u{1B164}-\u{1B167}]/u;

/** Where a Japanese small kana moves when the font gives no vertical form,
 *  in ems of its cell (right and up): the shift of the `vert` glyphs'
 *  ink from the horizontal ones in Noto Serif JP and Noto Sans JP, Shippori
 *  Mincho, BIZ UDMincho and Zen Old Mincho: 0.09–0.25 em right and
 *  0.06–0.26 em up (0.15 and 0.14 in Noto Serif JP). */
export const SMALL_KANA_OFFSET_EM = ALT_SMALL_KANA.offset!;

/**
 * How a grapheme is set in a vertical line of `region`'s Chinese or
 * Japanese (see the module comment). Reads the grapheme's first code
 * point; a sequence with a combining mark or a variation selector follows
 * its base.
 */
export function verticalOrientation(grapheme: string, region: CjkRegion = 'mainland'): VerticalGlyph {
  if (grapheme.length === 0) return SIDEWAYS;
  const c0 = grapheme.charCodeAt(0);
  if (c0 < 0x80) return SIDEWAYS;
  // CJK Unified Ideographs & Extension A are 100% UAX #50 `U` (0x3380..0xA4CF)
  // and outside every region-specific punctuation/quote set.
  if ((c0 >= 0x4E00 && c0 <= 0x9FFF) || (c0 >= 0x3400 && c0 <= 0x4DBF)) return UPRIGHT;
  const cp = c0 >= 0xD800 && c0 <= 0xDBFF ? grapheme.codePointAt(0)! : c0;
  const ch = String.fromCodePoint(cp);
  const japan = region === 'japan';
  // Japan sets 、。，． in the corner too, and ！？ upright and centred: a
  // Japanese font has no vertical form for them to move to the right.
  if (CORNER_MARKS.has(ch)) return region === 'mainland' || japan ? ALT_CORNER : UPRIGHT;
  if (EXCLAIM_MARKS.has(ch)) return region === 'mainland' ? ALT_EXCLAIM : UPRIGHT;
  // Japan turns ：； (UAX #50 `Tr`): the font's vertical form, else the
  // colon turned about its em box.
  if (COLON_MARKS.has(ch)) return region === 'mainland' ? ALT_COLON : japan ? ALT_ROTATE : UPRIGHT;
  if (TURNED.has(ch)) return STRETCHED.has(ch) ? ROTATE_STRETCH : ROTATE;
  const hans = HANS_QUOTES[ch];
  if (hans !== undefined) {
    if (region === 'mainland') return { orient: 'alternate', fallback: 'rotate', substitute: hans };
    return (japan ? JAPANESE_QUOTES[ch] : undefined) ?? ALT_ROTATE;
  }
  switch (uaxVerticalOrientation(cp)) {
    case 'U': return UPRIGHT;
    // Small kana and the like: in Japanese text the font's vertical form
    // (a small kana up and to the right of the horizontal one), else moved
    // there; Chinese text leaves them upright as they are (the bopomofo ㄧ
    // is `Tu` too).
    case 'Tu': return japan ? (SMALL_KANA_RE.test(ch) ? ALT_SMALL_KANA : ALT_UPRIGHT) : UPRIGHT;
    case 'Tr': return ALT_ROTATE;
    default: return SIDEWAYS;
  }
}

/** Whether a grapheme stands in a cell of its own in vertical text (every
 *  orientation but `sideways`). */
export function isVerticalCell(grapheme: string, region: CjkRegion = 'mainland'): boolean {
  return verticalOrientation(grapheme, region).orient !== 'sideways';
}

/** Where a mainland 、。，． moves when the font gives no vertical form, in
 *  ems of the cell: right and up (a horizontal 。 sits in the bottom-left
 *  quadrant, the vertical one in the top-right). Measured against the
 *  `vert` glyphs of Noto Serif SC: within 0.07 em for 、。，．. ！？ and ：；
 *  carry their own `offset` (half an em to the right, 0.08 and 0.22 em up),
 *  within 0.02 em of the font's. Japanese 、。，． use it too: the `vert`
 *  glyphs of Noto Serif JP move 0.59–0.62 em right and 0.60–0.65 em up,
 *  those of Shippori Mincho 0.61–0.65 and 0.62–0.66. */
export const CORNER_OFFSET_EM = { x: 0.6, y: -0.62 };

/** The size of a character's cell in a vertical line, in ems: half an em
 *  for the mainland interpunct (· ・, clreq §5.1), one em for
 *  every other character that stands in a cell (the Japanese ・ too,
 *  JLReq §3.1.2). `cls`, when the caller has
 *  it, is the grapheme's `cjkClassOf`. */
export function verticalCellEms(grapheme: string, region: CjkRegion = 'mainland', cls = cjkClassOf(grapheme)): number {
  return region === 'mainland' && cls === 'interpunct' ? 0.5 : 1;
}

/** One run of a vertical line: consecutive graphemes set alike. A
 *  `sideways` run holds a whole Latin word or number; every other run is
 *  one grapheme in a cell `cell` ems long. */
export interface VerticalRun {
  text: string;
  glyph: VerticalGlyph;
  /** The cell's length along the line, in ems (not on a sideways run). */
  cell?: number;
}

/** The numbers up to how many ASCII digits are set side by side in one
 *  upright cell (tate-chu-yoko) in vertical text: `cjk.uprightDigits`, 0
 *  (none), 2 (the default), 3 or 4. */
export type UprightDigits = 0 | 2 | 3 | 4;

const isAsciiDigit = (g: string | undefined): boolean => g !== undefined && g.length === 1 && g >= '0' && g <= '9';
const isAsciiLetter = (g: string | undefined): boolean => g !== undefined && g.length === 1 && /[A-Za-z]/.test(g);
const isGroupMark = (g: string | undefined): boolean => g === '.' || g === ',';

/**
 * The short numbers of `graphemes` a vertical line may stand in one cell,
 * where they start, with their length: every run of at most `digits` ASCII
 * digits, whole (a longer run is set sideways, never split), that is not
 * part of a word (no Latin letter touches it: `A4`, `mp3`, `3D` stay
 * sideways) nor of a number with digit grouping or a decimal point
 * (`10,000`, `3.14`: a `,` or `.` between it and another digit). Empty
 * when `digits` is 0. {@link uprightDigitRuns} then leaves out those that
 * run with Latin text.
 */
export function uprightDigitCandidates(graphemes: readonly string[], digits: number): Map<number, number> {
  const out = new Map<number, number>();
  if (!(digits > 0)) return out;
  for (let i = 0; i < graphemes.length; i++) {
    if (!isAsciiDigit(graphemes[i])) continue;
    let j = i;
    while (isAsciiDigit(graphemes[j + 1])) j++;
    const before = graphemes[i - 1];
    const after = graphemes[j + 1];
    const grouped = (isGroupMark(before) && isAsciiDigit(graphemes[i - 2])) || (isGroupMark(after) && isAsciiDigit(graphemes[j + 2]));
    if (j - i + 1 <= digits && !isAsciiLetter(before) && !isAsciiLetter(after) && !grouped) out.set(i, j - i + 1);
    i = j;
  }
  return out;
}

/** Spaces and the zero-width characters a number's neighbours are looked
 *  for past. */
const SKIPPED_RE = /^[\s\u00AD\u200B-\u200D\u2060\uFEFF]+$/;

/** Whether a number's neighbour is looked past (a space, a zero-width
 *  character). */
function isSkippedNeighbour(g: string): boolean {
  return SKIPPED_RE.test(g);
}

/** Marks a number's Latin neighbour is looked for past although a vertical
 *  line does not set them sideways: the en and em dashes, turned in a cell
 *  of their own (`pages 3–5 of`), and the curly quotes (`the “49” copies`).
 *  Chinese text uses them too; there the look reaches a Chinese character. */
const LOOKED_PAST = new Set(['–', '—', '‘', '’', '“', '”']);

const LETTER_RE = /^\p{L}/u;

/**
 * Whether the numbers of `graphemes` run with Latin text: `(from, to)`
 * tells it for the digits `graphemes[from, to)`, Latin text on both sides.
 * On each side the look goes past any spaces, digits (another number),
 * punctuation marks of a sideways run (UAX #50 `R`: `, . : ; ( ) ' " - /`
 * and the like) and the marks of {@link LOOKED_PAST}; the side is Latin
 * when the first other grapheme is a letter set sideways (Latin, Greek,
 * Cyrillic), and not when a Chinese character or mark, a sign that stands
 * upright (× © ℃) or the start or end of the text comes first: the colons
 * of `上午12:30:45开会` and the brackets of `见图(3)` lead to Chinese text,
 * those of `at 12:30 pm` and `said (7) of` to words. A text cut out of a
 * longer one so never reads a number as Latin that the whole text would
 * stand upright: its look stops sooner, on the same graphemes. Each side
 * is read once for the whole text (one pass each way).
 */
export function latinReader(graphemes: readonly string[], region: CjkRegion = 'mainland'): (from: number, to: number) => boolean {
  const n = graphemes.length;
  // What a grapheme says about the side it lies on: 1 Latin, 0 not, -1
  // looked past.
  const says = graphemes.map((g): -1 | 0 | 1 => {
    if (isSkippedNeighbour(g) || isAsciiDigit(g) || LOOKED_PAST.has(g)) return -1;
    if (verticalOrientation(g, region).orient !== 'sideways') return 0;
    return LETTER_RE.test(g) ? 1 : -1;
  });
  // left[i]: the look from `i` towards the start; right[i]: towards the end.
  const left = new Array<boolean>(n);
  const right = new Array<boolean>(n);
  for (let i = 0, reach = false; i < n; i++) left[i] = reach = says[i] === -1 ? reach : says[i] === 1;
  for (let i = n - 1, reach = false; i >= 0; i--) right[i] = reach = says[i] === -1 ? reach : says[i] === 1;
  return (from, to) => from > 0 && to < n && left[from - 1]! && right[to]!;
}

/**
 * Where the automatic tate-chu-yoko cells of `graphemes` start, with their
 * length: the short numbers of {@link uprightDigitCandidates} but those
 * that run with Latin text ({@link latinReader}): a number between two
 * Latin words (`printed in 49 and 32 copies`) follows the sentence it is
 * part of, which is set sideways (#222). A number next to a Chinese
 * character, or alone between Chinese text, stands upright.
 */
export function uprightDigitRuns(graphemes: readonly string[], digits: number, region: CjkRegion = 'mainland'): Map<number, number> {
  const out = uprightDigitCandidates(graphemes, digits);
  if (out.size === 0) return out;
  const latin = latinReader(graphemes, region);
  for (const [i, n] of out) if (latin(i, i + n)) out.delete(i);
  return out;
}

const HALF_MARKS = new Set(['!', '?']);
const FULL_MARKS = new Set(['！', '？']);
/** Every exclamation and question mark a pair must not touch. */
const PAIR_BLOCKERS = new Set(['!', '?', '！', '？', '﹗', '﹖', '‼', '⁇', '⁈', '⁉']);

/** The half-width marks a full-width pair is painted with in its cell
 *  (`VerticalGlyph.paintAs`): ！？ → !?. */
function halfWidthPair(pair: string): string {
  return [...pair].map((c) => String.fromCodePoint(c.codePointAt(0)! - 0xFEE0)).join('');
}

/** Whether `a` and `b` are a pair of exclamation or question marks of one
 *  width (!! !? ?! ?? or ！！ ！？ ？！ ？？). */
function isMarkPair(a: string | undefined, b: string | undefined): boolean {
  if (a === undefined || b === undefined) return false;
  return (HALF_MARKS.has(a) && HALF_MARKS.has(b)) || (FULL_MARKS.has(a) && FULL_MARKS.has(b));
}

/**
 * Whether `graphemes[i, i + 2)` is a pair of exclamation and question marks
 * Japanese vertical text sets side by side in one upright cell (JLReq
 * §3.1.10; ja-typography §8): !! !? ?! ?? or ！！ ！？ ？！ ？？, exactly two
 * (a third mark on either side leaves all of them as they are). Half-width
 * marks pair only outside a Latin run: no letter, digit or other mark set
 * sideways touches them (`Wow!!`, `(!?)` and `12!!` run sideways with their
 * text); a space may. The composer reads its units by the same rule
 * (`cjkCompose.ts`), so a line paints the cells it measured.
 */
export function isUprightMarkPair(graphemes: readonly string[], i: number, region: CjkRegion): boolean {
  if (region !== 'japan' || !isMarkPair(graphemes[i], graphemes[i + 1])) return false;
  const before = graphemes[i - 1];
  const after = graphemes[i + 2];
  if ((before !== undefined && PAIR_BLOCKERS.has(before)) || (after !== undefined && PAIR_BLOCKERS.has(after))) return false;
  if (FULL_MARKS.has(graphemes[i]!)) return true;
  const latin = (g: string | undefined): boolean => g !== undefined && !/^\s+$/.test(g) && verticalOrientation(g, region).orient === 'sideways';
  return !latin(before) && !latin(after);
}

/** The one-cell glyph of a mark pair (see {@link isUprightMarkPair}): a
 *  full-width pair is painted with the half-width marks, which fit the
 *  cell where the full-width ones would be squeezed to half their width. */
export function markPairGlyph(pair: string): VerticalGlyph {
  return FULL_MARKS.has([...pair][0]!) ? { orient: 'tcy', paintAs: halfWidthPair(pair) } : TCY;
}

/** Cut `text` into the runs a vertical line paints and measures: sideways
 *  graphemes joined into runs, every other grapheme a cell of its own. An
 *  apostrophe or interpunct between two letters of a Latin word runs
 *  sideways with it (see `isWordInnerMark`), as the composer measures it.
 *  With `uprightDigits` (`cjk.uprightDigits`), each short number
 *  ({@link uprightDigitRuns}) is one `tcy` cell; in Japanese text, so is
 *  each pair of exclamation and question marks ({@link
 *  isUprightMarkPair}). */
export function verticalRuns(graphemes: readonly string[], region: CjkRegion = 'mainland', uprightDigits = 0): VerticalRun[] {
  const out: VerticalRun[] = [];
  const tcy = uprightDigitRuns(graphemes, uprightDigits, region);
  let side = '';
  for (let i = 0; i < graphemes.length; i++) {
    const g = graphemes[i]!;
    const combined = tcy.get(i);
    if (combined !== undefined) {
      if (side) {
        out.push({ text: side, glyph: SIDEWAYS });
        side = '';
      }
      out.push({ text: graphemes.slice(i, i + combined).join(''), glyph: TCY, cell: 1 });
      i += combined - 1;
      continue;
    }
    if (region === 'japan' && isUprightMarkPair(graphemes, i, region)) {
      if (side) {
        out.push({ text: side, glyph: SIDEWAYS });
        side = '';
      }
      const pair = g + graphemes[i + 1]!;
      out.push({ text: pair, glyph: markPairGlyph(pair), cell: 1 });
      i += 1;
      continue;
    }
    const glyph = isWordInnerMark(g, graphemes[i - 1], graphemes[i + 1]) ? SIDEWAYS : verticalOrientation(g, region);
    if (glyph.orient === 'sideways') {
      side += g;
      continue;
    }
    if (side) {
      out.push({ text: side, glyph: SIDEWAYS });
      side = '';
    }
    out.push({ text: g, glyph, cell: verticalCellEms(g, region) });
  }
  if (side) out.push({ text: side, glyph: SIDEWAYS });
  return out;
}

/** How the author set a run of vertical text apart (`VDTLineSegment.tcy`,
 *  `VDTLineSegment.orientation`): `'tcy'` (`:tcy[…]`), one upright cell;
 *  `'upright'` (`:upright[…]`), every character upright in a cell of its
 *  own; `'sideways'` (`:sideways[…]`), the whole run turned. */
export type ForcedOrientation = 'tcy' | 'upright' | 'sideways';

/** The runs of a text whose orientation the author forced (see
 *  {@link ForcedOrientation}): one `tcy` cell, one upright cell per
 *  grapheme, or one sideways run. A cell of two full-width ！？ in
 *  Japanese text (`region`; the composer sets a pair in one, see {@link
 *  isUprightMarkPair}) is painted with the half-width marks. */
export function forcedVerticalRuns(graphemes: readonly string[], orient: ForcedOrientation, region?: CjkRegion): VerticalRun[] {
  if (graphemes.length === 0) return [];
  if (orient === 'tcy') {
    const text = graphemes.join('');
    const glyph = region === 'japan' && graphemes.length === 2 && isMarkPair(graphemes[0], graphemes[1]) ? markPairGlyph(text) : TCY;
    return [{ text, glyph, cell: 1 }];
  }
  if (orient === 'sideways') return [{ text: graphemes.join(''), glyph: SIDEWAYS }];
  return graphemes.map((g) => ({ text: g, glyph: UPRIGHT, cell: 1 }));
}

/** The orientation a segment's author forced, if any. */
export function segmentOrientation(seg: { tcy?: boolean; orientation?: 'upright' | 'sideways' }): ForcedOrientation | undefined {
  return seg.tcy ? 'tcy' : seg.orientation;
}

/** Whether `text` holds a character that stands in a cell of its own in
 *  vertical text (see {@link verticalRuns}), a short number included when
 *  `uprightDigits` may set it in a cell (the measurer passes the document's
 *  `cjk.uprightDigits`, as the painters do): any candidate of
 *  {@link uprightDigitCandidates}, also one that runs with Latin text, so a
 *  paragraph holding one is measured by the formatted path, which reads
 *  each number with its paragraph (`sidewaysNumberSpans`). ASCII letters
 *  never do; in Japanese text (`region`), a pair of half-width marks set
 *  in one cell does ({@link isUprightMarkPair}). */
export function holdsVerticalCell(text: string, uprightDigits: number, region?: CjkRegion): boolean {
  if (uprightDigits > 0 && /[0-9]/.test(text) && uprightDigitCandidates([...text], uprightDigits).size > 0) return true;
  if (region === 'japan' && /[!?][!?]/.test(text)) {
    const graphemes = [...text];
    for (let i = 0; i + 1 < graphemes.length; i++) if (isUprightMarkPair(graphemes, i, region)) return true;
  }
  if (!/[^\u0000-\u007F]/.test(text)) return false;
  for (const ch of text) {
    if (ch.charCodeAt(0) < 0x80) continue;
    if (verticalOrientation(ch).orient !== 'sideways') return true;
  }
  return false;
}
