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

/** How long one request for the rules of a language may take, the first
 *  time and the second: a request that never answers (a worker's first one
 *  can go unanswered under a test harness's interception) must not hold
 *  the layout, and the second request comes back. */
const RULES_TIMEOUTS_MS = [8_000, 20_000];

async function fetchRules(url: string): Promise<string> {
  let last: unknown;
  for (const ms of RULES_TIMEOUTS_MS) {
    try {
      const res = await fetch(url, { signal: AbortSignal.timeout(ms) });
      if (!res.ok) throw new Error(`HTTP ${res.status}`);
      return await res.text();
    } catch (err) {
      last = err;
      if (!(err instanceof Error) || err.name !== 'TimeoutError') break;
    }
  }
  throw last;
}

/** Whether the rules of `locale` failed to load ({@link fetchSpeechRules}):
 *  the engine then reads in its default language, so its speech is not
 *  taken. */
export const speechRulesFailed = (locale: string): boolean => failed.has(locale);

/** Give the engine, before it loads, a loader that fetches the rules of a
 *  language from `SREfeature.json` (else {@link SPEECH_RULES_URL}). A loader
 *  the host set (`SREfeature.custom`) is kept. A worker's engine would read
 *  them from the disk, a page's through XMLHttpRequest, which says nothing
 *  of a failure. */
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
      } catch (err) {
        failed.add(locale);
        throw err;
      }
    },
  };
}
