// What assistive technology gets from one formula (#1978): its MathML, the
// alt text the HTML and EPUB outputs name it by, its spoken reading and its
// braille cells, with the book's `math` and `braille` settings. The maths
// engine and the speech engine load on the first formula read (on this
// page, apart from the layout worker's); readings run one at a time, since
// braille leaves the speech engine set for braille.

import {
  expandMathMacros,
  initMathEngine,
  initMathSpeech,
  mathAltText,
  mathBraille,
  mathMLOf,
  mathSpeech,
  mathSpeechLocale,
  type BrailleMathCode,
  type MathMacros,
  type MathSpeechStyle,
  type ResolvedBrailleConfig,
} from 'postext';

/** The settings a reading follows. */
export interface ReadingSettings {
  macros?: MathMacros;
  altText: 'tex' | 'speech' | 'none';
  /** The language formulas are read in (`math.speech.locale`, else the
   *  book's). */
  locale: string;
  style: MathSpeechStyle;
  /** The braille edition's text code and formula code. */
  brailleCode: ResolvedBrailleConfig['code'];
  brailleMath: BrailleMathCode;
}

export type SpeechReading =
  | { status: 'ok'; text: string; locale: string }
  | { status: 'unavailable'; locale: string }
  | { status: 'failed'; reason: string };

export interface BrailleReading {
  /** The code the cells are in: Nemeth, or the TeX in the text's code. */
  code: 'nemeth' | 'latex';
  cells: string;
  /** Nemeth was asked for and could not be written: why. */
  fallback?: string;
}

export interface FormulaReading {
  /** The `<math>` element, or null when the TeX does not parse. */
  mathml: string | null;
  error?: string;
  /** Elements outside MathML Core and macros nobody defined. */
  unsupported: string[];
  unknownMacros: string[];
  /** What names the formula's drawing in HTML and EPUB ('' with
   *  `altText: 'none'`). */
  altText: string;
  speech: SpeechReading;
  braille: BrailleReading | null;
}

const BLANK = '⠀';
const isEightDot = (ch: string): boolean => {
  const c = ch.charCodeAt(0);
  return c >= 0x2800 && c <= 0x28ff && c - 0x2800 > 63;
};

const message = (e: unknown): string => (e instanceof Error ? e.message : String(e));

/** The TeX in braille, uncontracted, in the text's code; with the switch
 *  indicators UEB sets round Nemeth when `nemeth` is given. */
async function brailleOf(tex: string, display: boolean, s: ReadingSettings): Promise<BrailleReading> {
  const { BRAILLE_TABLES, translateText } = await import('postext/braille');
  const table = BRAILLE_TABLES[s.brailleCode];
  const latex = (fallback?: string): BrailleReading => ({ code: 'latex', cells: translateText(tex.trim(), { table, grade: 1 }), ...(fallback ? { fallback } : {}) });
  if (s.brailleMath === 'latex') return latex();
  let cells: string | null = null;
  let why = 'the formula does not parse';
  try {
    cells = await mathBraille(tex, display, 'nemeth');
  } catch (e) {
    why = message(e) || 'the speech engine did not load';
  }
  if (!cells) return latex(why);
  if ([...cells].some(isEightDot)) return latex('the braille has eight-dot cells');
  const nemeth = cells.replace(/ /g, BLANK);
  return { code: 'nemeth', cells: table.nemeth ? `${table.nemeth.open}${BLANK}${nemeth}${BLANK}${table.nemeth.close}` : nemeth };
}

async function read(rawTex: string, display: boolean, s: ReadingSettings): Promise<FormulaReading> {
  await initMathEngine();
  const tex = expandMathMacros(rawTex, s.macros);
  const ml = mathMLOf(tex, display);
  const base = {
    mathml: ml && !ml.error ? ml.mathml : null,
    ...(ml?.error ? { error: ml.error } : {}),
    unsupported: ml?.unsupported ?? [],
    unknownMacros: ml?.unknownMacros ?? [],
  };
  if (!ml || ml.error) {
    return { ...base, altText: s.altText === 'none' ? '' : rawTex, speech: { status: 'failed', reason: ml?.error ?? 'the formula does not parse' }, braille: null };
  }
  const language = mathSpeechLocale(s.locale);
  let speech: SpeechReading;
  if (!language) {
    speech = { status: 'unavailable', locale: s.locale };
  } else {
    try {
      await initMathSpeech(s.locale, s.style);
      const text = mathSpeech(tex, display, s.locale, s.style);
      speech = text ? { status: 'ok', text, locale: language } : { status: 'failed', reason: 'the speech engine gave no reading' };
    } catch (e) {
      speech = { status: 'failed', reason: message(e) };
    }
  }
  // Read while the engine is set for speech: braille sets it otherwise.
  const alt = mathAltText(tex, display, s);
  const altText = alt === tex ? rawTex : alt;
  let braille: BrailleReading | null;
  try {
    braille = await brailleOf(tex, display, s);
  } catch {
    braille = null;
  }
  // Leave the engine set for speech, for the HTML viewer's names.
  if (language && speech.status === 'ok') await initMathSpeech(s.locale, s.style).catch(() => false);
  return { ...base, altText, speech, braille };
}

let queue: Promise<unknown> = Promise.resolve();

/** Read `tex` with the settings `s`. Readings run in the order asked. */
export function readFormula(tex: string, display: boolean, s: ReadingSettings): Promise<FormulaReading> {
  const next = queue.then(() => read(tex, display, s));
  queue = next.catch(() => undefined);
  return next;
}

/** A string that changes when what a reading depends on does. */
export function readingKey(tex: string, display: boolean, s: ReadingSettings): string {
  return JSON.stringify([tex, display, s.macros ?? null, s.altText, s.locale, s.style, s.brailleCode, s.brailleMath]);
}
