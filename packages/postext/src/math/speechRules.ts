// Where the Speech Rule Engine is read from when the page or worker cannot
// resolve it, and where it reads the rules of each language (#1959, #1979):
// its own files on esm.sh, at the version installed.

/** The rules of each language, one JSON file per language. */
export const SPEECH_RULES_URL = 'https://esm.sh/speech-rule-engine@4.1.4/lib/mathmaps';
/** The engine's API module, for a page with no bundler or import map. */
export const SPEECH_CDN_MODULE = 'https://esm.sh/speech-rule-engine@4.1.4/mjs/common/system.js';
/** The XML DOM and the XPath engine a worker lends it (./speechWorker.ts). */
export const XMLDOM_CDN_MODULE = 'https://esm.sh/@xmldom/xmldom@0.9.12';
export const XPATH_CDN_MODULE = 'https://esm.sh/wicked-good-xpath@1.3.0';

type Feature = { json?: string; custom?: (locale: string) => Promise<string> };

/** The engine's settings a host gives it before it loads (`SREfeature`). */
export const sreFeature = (): Feature | undefined => (globalThis as { SREfeature?: Feature }).SREfeature;

const failed = new Set<string>();

/** How long one request for the rules of a language may take, try after
 *  try: a request that never answers (a worker's first one can go
 *  unanswered under a test harness's interception) must not hold the
 *  layout, and a later request comes back. */
const RULES_TIMEOUTS_MS = [8_000, 20_000, 20_000];
/** The pause before each try after the first, so a CDN or a harness that
 *  dropped a request (a reset connection, a 502) has a moment (#2108). */
const RULES_RETRY_PAUSE_MS = [0, 400, 1_500];

/** An answer worth asking for again: the server busy or down for a moment.
 *  A 404 or a 403 will not change. */
const transientStatus = (status: number): boolean => status === 408 || status === 429 || status >= 500;

class RulesHttpError extends Error {
  constructor(readonly status: number) {
    super(`HTTP ${status}`);
  }
}

async function fetchRules(url: string): Promise<string> {
  let last: unknown;
  for (let i = 0; i < RULES_TIMEOUTS_MS.length; i++) {
    if (RULES_RETRY_PAUSE_MS[i]) await new Promise((r) => setTimeout(r, RULES_RETRY_PAUSE_MS[i]));
    try {
      const res = await fetch(url, { signal: AbortSignal.timeout(RULES_TIMEOUTS_MS[i]!) });
      if (!res.ok) throw new RulesHttpError(res.status);
      const text = await res.text();
      JSON.parse(text);
      return text;
    } catch (err) {
      last = err;
      // A missing file stays missing; a timeout, a dropped connection
      // ("Failed to fetch"), a cut-off body or a 5xx is asked again.
      if (err instanceof RulesHttpError && !transientStatus(err.status)) break;
    }
  }
  throw last;
}

/** Whether the rules of `locale` failed to load ({@link fetchSpeechRules}):
 *  the engine then has no maps for it, so its speech is not taken. */
export const speechRulesFailed = (locale: string): boolean => failed.has(locale);

/** The languages whose rules did not load, in the order asked. */
export const speechRulesFailures = (): string[] => [...failed];

/** Tests only: forget which languages failed. @internal */
export function resetSpeechRulesForTests(): void {
  failed.clear();
}

/** Give the engine, before it loads, a loader that fetches the rules of a
 *  language from `SREfeature.json` (else {@link SPEECH_RULES_URL}). A loader
 *  the host set (`SREfeature.custom`) is kept. A worker's engine would read
 *  them from the disk, a page's through XMLHttpRequest, which says nothing
 *  of a failure.
 *
 *  The loader never rejects (#2108): on a rejection the engine writes
 *  `Unable to load locale: …` to the console and falls back to its default
 *  language. A language that did not load, after every try, is answered
 *  with no maps and recorded here; the setup that asked for it then fails
 *  (./speech.ts), and the book's alt text keeps the TeX with a `math`
 *  warning that says why. */
export function fetchSpeechRules(): void {
  const g = globalThis as { SREfeature?: Feature };
  if (g.SREfeature?.custom) return;
  g.SREfeature = {
    ...g.SREfeature,
    custom: async (locale) => {
      try {
        const text = await fetchRules(`${sreFeature()?.json ?? SPEECH_RULES_URL}/${locale}.json`);
        failed.delete(locale);
        return text;
      } catch {
        failed.add(locale);
        return '{}';
      }
    },
  };
}
