// Spoken text and braille for formulas (#1959), from the MathML of
// ./mathml.ts through the Speech Rule Engine, the one MathJax ships. It is
// loaded only when a book asks for it (`math.altText: 'speech'`, or a
// caller wants braille): about 1 MB, plus the rules of one language.
import { mathMLOf } from './mathml.js';
import { fetchSpeechRules, resetSpeechRulesForTests, SPEECH_CDN_MODULE, SPEECH_RULES_URL, speechRulesFailed, XMLDOM_CDN_MODULE, XPATH_CDN_MODULE } from './speechRules.js';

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
/** Why the engine did not load or set up, the last time it was asked. */
let failure: string | null = null;
/** The engine's current setting: `locale|domain|modality`. */
let current = '';
const spoken = new Map<string, string>();

/** Where the engine runs: a page (it parses MathML with the page's DOM),
 *  Node (its own build, with Node's XML DOM), or a worker with no DOM,
 *  where an XML DOM is lent to it (#1979, ./speechWorker.ts). */
type SpeechRuntime = 'page' | 'node' | 'worker';
let runtimeOverride: SpeechRuntime | undefined;
const runtime = (): SpeechRuntime => {
  if (runtimeOverride) return runtimeOverride;
  if (hasDocument()) return 'page';
  const p = (globalThis as { process?: { versions?: { node?: string } } }).process;
  return typeof p?.versions?.node === 'string' ? 'node' : 'worker';
};

/** Tests only: take the engine's path for `r` (undefined: as found), with
 *  the engine unloaded. @internal */
export function setSpeechRuntimeForTests(r: SpeechRuntime | undefined): void {
  runtimeOverride = r;
  sre = null;
  loading = null;
  failure = null;
  current = '';
  queue = Promise.resolve();
  spoken.clear();
  resetSpeechRulesForTests();
}

/** The engine in a worker: bundled with the XML DOM and the XPath engine it
 *  is lent, or, where the bare names do not resolve, the three from esm.sh,
 *  lent the same way. */
async function workerEngine(): Promise<Sre> {
  try {
    return (await import('./speechWorker.js')).engine as unknown as Sre;
  } catch {
    const env = await import('./speechWorkerEnv.js');
    try {
      const [xmldom, wgx] = await Promise.all([import(/* webpackIgnore: true */ /* turbopackIgnore: true */ /* @vite-ignore */ XMLDOM_CDN_MODULE), import(/* webpackIgnore: true */ /* turbopackIgnore: true */ /* @vite-ignore */ XPATH_CDN_MODULE)]);
      env.lendSpeechGlobals(xmldom, wgx);
      return (await import(/* webpackIgnore: true */ /* turbopackIgnore: true */ /* @vite-ignore */ SPEECH_CDN_MODULE)) as Sre;
    } finally {
      env.returnGlobals();
    }
  }
}

async function load(): Promise<Sre> {
  if (sre) return sre;
  loading ??= (async () => {
    // In a page, the engine's API module alone: its package entry also sets
    // up its command line, which asks for Node's `require`. A page with no
    // bundler or import map cannot resolve the bare name: esm.sh then.
    // It reads its rules as it loads, from the address `SREfeature` gives.
    const where = runtime();
    const g = globalThis as { SREfeature?: Record<string, unknown> };
    if (where === 'page') {
      g.SREfeature = { json: SPEECH_RULES_URL, ...g.SREfeature };
      fetchSpeechRules();
    }
    const mod = (where === 'page'
      ? await import('speech-rule-engine/mjs/common/system.js').catch(() => import(/* webpackIgnore: true */ /* turbopackIgnore: true */ /* @vite-ignore */ SPEECH_CDN_MODULE))
      : where === 'node'
        ? await import('speech-rule-engine')
        : await workerEngine()) as unknown as Sre & { default?: Sre };
    const engine = typeof mod.setupEngine === 'function' ? mod : mod.default!;
    sre = engine;
    return engine;
  })().catch((err: unknown) => {
    loading = null;
    throw err;
  });
  return loading;
}

/** Whether the engine runs on a page with a DOM (it parses MathML with it). */
const hasDocument = (): boolean => typeof (globalThis as { document?: unknown }).document !== 'undefined';

/** Why spoken alt text fell back to the TeX here, the last time the speech
 *  engine was asked for ({@link initMathSpeech}): it could not load (no
 *  network for its rules, a blocked address) or set up. Null when it loaded,
 *  or was never asked for. The `math` warning `speechFallback` reports it. */
export function mathSpeechError(): string | null {
  return failure;
}

/** The engine's language for a book's locale (`es-MX` → `es`), or null when
 *  it does not speak it. */
export function mathSpeechLocale(locale: string | undefined): string | null {
  const base = (locale ?? 'en').toLowerCase().split(/[-_]/)[0]!;
  const map: Record<string, string> = { no: 'nb' };
  const l = map[base] ?? base;
  return (MATH_SPEECH_LOCALES as readonly string[]).includes(l) ? l : null;
}

/** The longest the engine may take to read a language's rules. */
const SETUP_TIMEOUT_MS = 45_000;

/** The rules every language is read with: the engine's shared maps and its
 *  default language, loaded before the language asked for. */
const SHARED_RULES = ['base', 'en'];

/** The settings asked for, one after another (#2108): the engine has one
 *  language at a time, and two setups at once (speech and braille, two
 *  books) would each wait on the other's rules and leave `current` naming
 *  a setting the engine no longer has. */
let queue: Promise<unknown> = Promise.resolve();

function setup(locale: string, domain: string, modality: 'speech' | 'braille'): Promise<Sre> {
  const run = queue.then(() => setupNow(locale, domain, modality));
  queue = run.catch(() => undefined);
  return run;
}

async function setupNow(locale: string, domain: string, modality: 'speech' | 'braille'): Promise<Sre> {
  const engine = await load();
  const key = `${locale}|${domain}|${modality}`;
  if (current === key) return engine;
  current = '';
  await engine.setupEngine({
    locale,
    domain,
    modality,
    ...(runtime() === 'page' ? { json: SPEECH_RULES_URL } : {}),
  });
  // The engine's promise never settles when a rules file failed and it
  // then trips over the missing maps: past the limit, no speech.
  let timer: ReturnType<typeof setTimeout> | undefined;
  await Promise.race([
    engine.engineReady(),
    new Promise<never>((_, reject) => { timer = setTimeout(() => reject(new Error(`the speech engine did not get ready for "${locale}"`)), SETUP_TIMEOUT_MS); }),
  ]).finally(() => clearTimeout(timer));
  const missing = [...SHARED_RULES, locale].filter(speechRulesFailed);
  if (missing.length) throw new Error(`the speech rules for ${missing.map((l) => `"${l}"`).join(', ')} did not load`);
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
  try {
    await setup(l, domainOf(l, style), 'speech');
    failure = null;
  } catch (err) {
    failure = err instanceof Error ? err.message : String(err);
    throw err;
  }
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
