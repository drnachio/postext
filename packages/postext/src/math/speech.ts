// Spoken text and braille for formulas (#1959), from the MathML of
// ./mathml.ts through the Speech Rule Engine, the one MathJax ships. It is
// loaded only when a book asks for it (`math.altText: 'speech'`, or a
// caller wants braille): about 1 MB, plus the rules of one language.
import { mathMLOf } from './mathml.js';

/** The languages the engine speaks. Another language falls back to the TeX,
 *  with a `math` warning. */
export const MATH_SPEECH_LOCALES = ['en', 'es', 'ca', 'fr', 'de', 'it', 'da', 'nb', 'nn', 'sv', 'af', 'hi', 'ko'] as const;

/** How a formula is read aloud: ClearSpeak (English only, plain words) or
 *  MathSpeak (every language, closer to the symbols). */
export type MathSpeechStyle = 'clearspeak' | 'mathspeak';

/** Braille codes: Nemeth (US) or the Euro (German-based) code. */
export type MathBrailleCode = 'nemeth' | 'euro';

interface Sre {
  setupEngine(options: Record<string, unknown>): Promise<void>;
  engineReady(): Promise<void>;
  toSpeech(mathml: string): string;
}

let sre: Sre | null = null;
let loading: Promise<Sre> | null = null;
/** The engine's current setting: `locale|domain|modality`. */
let current = '';
const spoken = new Map<string, string>();

/** Where a page reads the rules of each language, and the engine itself
 *  when it cannot resolve it: the engine's own files on esm.sh, at the
 *  version installed. */
const BROWSER_RULES = 'https://esm.sh/speech-rule-engine@4.1.4/lib/mathmaps';
const CDN_MODULE = 'https://esm.sh/speech-rule-engine@4.1.4/mjs/common/system.js';

async function load(): Promise<Sre> {
  if (sre) return sre;
  loading ??= (async () => {
    // In a page, the engine's API module alone: its package entry also sets
    // up its command line, which asks for Node's `require`. A page with no
    // bundler or import map cannot resolve the bare name: esm.sh then.
    // It reads its rules as it loads, from the address `SREfeature` gives.
    const g = globalThis as { SREfeature?: Record<string, unknown> };
    if (hasDocument()) g.SREfeature = { json: BROWSER_RULES, ...g.SREfeature };
    const mod = (hasDocument()
      ? await import('speech-rule-engine/mjs/common/system.js').catch(() => import(/* @vite-ignore */ CDN_MODULE))
      : await import('speech-rule-engine')) as unknown as Sre & { default?: Sre };
    const engine = typeof mod.setupEngine === 'function' ? mod : mod.default!;
    sre = engine;
    return engine;
  })().catch((err: unknown) => {
    loading = null;
    throw err;
  });
  return loading;
}

/** Whether the engine runs on a page with a DOM (it parses MathML with it);
 *  elsewhere it is Node's build, with its own parser. */
const hasDocument = (): boolean => typeof (globalThis as { document?: unknown }).document !== 'undefined';


/** The engine's language for a book's locale (`es-MX` → `es`), or null when
 *  it does not speak it. */
export function mathSpeechLocale(locale: string | undefined): string | null {
  const base = (locale ?? 'en').toLowerCase().split(/[-_]/)[0]!;
  const map: Record<string, string> = { no: 'nb' };
  const l = map[base] ?? base;
  return (MATH_SPEECH_LOCALES as readonly string[]).includes(l) ? l : null;
}

async function setup(locale: string, domain: string, modality: 'speech' | 'braille'): Promise<Sre> {
  const engine = await load();
  const key = `${locale}|${domain}|${modality}`;
  if (current === key) return engine;
  await engine.setupEngine({
    locale,
    domain,
    modality,
    ...(hasDocument() ? { json: BROWSER_RULES } : {}),
  });
  await engine.engineReady();
  current = key;
  return engine;
}

/** The domain for a style: ClearSpeak is only written for English. */
const domainOf = (locale: string, style: MathSpeechStyle): string => (style === 'clearspeak' && locale === 'en' ? 'clearspeak' : 'mathspeak');

/**
 * Load the speech engine for `locale` and `style`. Await it before
 * {@link mathSpeech} gives speech instead of null; PDF and EPUB exports call
 * it themselves when the book asks for spoken alt text. Resolves false when
 * the engine does not speak the language. Needs the maths engine
 * ({@link initMathEngine}) for the MathML it reads.
 */
export async function initMathSpeech(locale: string | undefined, style: MathSpeechStyle = 'clearspeak'): Promise<boolean> {
  const l = mathSpeechLocale(locale);
  if (!l) return false;
  await setup(l, domainOf(l, style), 'speech');
  return true;
}

/** Whether {@link mathSpeech} can speak `locale` in `style` now. */
export function isMathSpeechReady(locale: string | undefined, style: MathSpeechStyle = 'clearspeak'): boolean {
  const l = mathSpeechLocale(locale);
  return !!l && current === `${l}|${domainOf(l, style)}|speech`;
}

/** The MathML the engine reads: an upright letter (`\operatorname{E}`,
 *  `\mathrm{d}`) is read as the letter, not as "normal E". */
const forSpeech = (mathml: string): string => mathml.replace(/<mi mathvariant="normal">/g, '<mi>');

/** `tex` read aloud ("a over b plus x squared"), or null when the speech
 *  engine is not set up for `locale` ({@link initMathSpeech}), the maths
 *  engine is not running, or the TeX does not parse. Cached. */
export function mathSpeech(tex: string, display: boolean, locale: string | undefined, style: MathSpeechStyle = 'clearspeak'): string | null {
  if (!sre || !isMathSpeechReady(locale, style)) return null;
  const key = `${current}|${display ? 'D' : 'I'}|${tex}`;
  const hit = spoken.get(key);
  if (hit !== undefined) return hit;
  const ml = mathMLOf(tex, display);
  if (!ml || ml.error) return null;
  let text: string;
  try {
    text = sre.toSpeech(forSpeech(ml.mathml)).trim();
  } catch {
    return null;
  }
  if (!text) return null;
  spoken.set(key, text);
  if (spoken.size > 8192) spoken.delete(spoken.keys().next().value!);
  return text;
}

/** `tex` in braille (Nemeth or the Euro code), as Unicode braille cells.
 *  Leaves the speech engine set for braille: call {@link initMathSpeech}
 *  again before more speech. */
export async function mathBraille(tex: string, display: boolean, code: MathBrailleCode = 'nemeth'): Promise<string | null> {
  const ml = mathMLOf(tex, display);
  if (!ml || ml.error) return null;
  const engine = await setup(code, 'default', 'braille');
  try {
    return engine.toSpeech(forSpeech(ml.mathml)).trim() || null;
  } catch {
    return null;
  }
}
