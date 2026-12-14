import { describe, it, expect, beforeAll, afterAll, vi } from 'vitest';
// @ts-expect-error -- a Node built-in: the package compiles without @types/node.
import { readFileSync as readFile } from 'node:fs';
import { initMathEngine } from '../../math/index.js';
import { initMathSpeech, isMathSpeechReady, mathBraille, mathSpeech, mathSpeechError, setSpeechRuntimeForTests } from '../../math/speech.js';

// The speech rules fetched as a flaky network serves them (#2108): the
// Cookbook's Sandbox check failed on `Unable to load locale: en`, which the
// engine logs when a rules file does not load. A dropped connection or a
// 5xx is asked again; a file that never loads is recorded, not logged.

class StubCtx {
  font = '';
  measureText(s: string): { width: number } {
    return { width: s.length * 7 };
  }
}
(globalThis as unknown as { OffscreenCanvas: unknown }).OffscreenCanvas = class {
  getContext(): StubCtx {
    return new StubCtx();
  }
};

const readFileSync = readFile as (path: URL, encoding: 'utf8') => string;
const rulesDir = new URL('../../../node_modules/speech-rule-engine/lib/mathmaps/', import.meta.url);
/** Per language, the failures to give before the file: a thrown
 *  `TypeError` (a dropped connection) or an HTTP status. */
const flaky = new Map<string, (number | 'drop')[]>();
const asked = new Map<string, number>();
const fakeFetch = async (url: string): Promise<Response> => {
  const locale = url.match(/\/([a-z]+)\.json$/)?.[1] ?? '';
  asked.set(locale, (asked.get(locale) ?? 0) + 1);
  const next = flaky.get(locale)?.shift();
  if (next === 'drop') throw new TypeError('Failed to fetch');
  if (typeof next === 'number') return new Response('', { status: next });
  return new Response(readFileSync(new URL(`${locale}.json`, rulesDir), 'utf8'));
};

const consoleErrors: unknown[][] = [];

beforeAll(async () => {
  vi.stubGlobal('fetch', fakeFetch);
  vi.spyOn(console, 'error').mockImplementation((...args: unknown[]) => { consoleErrors.push(args); });
  setSpeechRuntimeForTests('worker');
  await initMathEngine();
}, 60_000);

afterAll(() => {
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
  setSpeechRuntimeForTests(undefined);
});

describe('speech rules over a flaky network', () => {
  it('asks again when the default language drops or answers 503, and speaks the book language', async () => {
    flaky.set('base', [503]);
    flaky.set('en', ['drop', 502]);
    expect(await initMathSpeech('es', 'mathspeak')).toBe(true);
    expect(asked.get('base')).toBe(2);
    expect(asked.get('en')).toBe(3);
    expect(mathSpeech('\\frac{a}{b}', false, 'es', 'mathspeak')).toMatch(/fracción|sobre/);
    expect(mathSpeechError()).toBeNull();
    expect(consoleErrors).toEqual([]);
  }, 60_000);

  it('does not ask again for a missing file, logs nothing and falls back with the reason', async () => {
    flaky.set('de', [404, 404, 404]);
    await expect(initMathSpeech('de', 'mathspeak')).rejects.toThrow(/"de" did not load/);
    expect(asked.get('de')).toBe(1);
    expect(mathSpeechError()).toMatch(/"de"/);
    expect(isMathSpeechReady('de', 'mathspeak')).toBe(false);
    expect(consoleErrors).toEqual([]);
  }, 60_000);

  it('makes setups asked at once one after another', async () => {
    const [en, braille, es] = await Promise.all([
      initMathSpeech('en'),
      mathBraille('x^2', false, 'nemeth'),
      initMathSpeech('es', 'mathspeak'),
    ]);
    expect(en).toBe(true);
    expect(braille).toBeTruthy();
    expect(es).toBe(true);
    // The last setup asked is the engine's setting, and it speaks it.
    expect(isMathSpeechReady('es', 'mathspeak')).toBe(true);
    expect(isMathSpeechReady('en')).toBe(false);
    expect(mathSpeech('x^2', false, 'es', 'mathspeak')).toBeTruthy();
    expect(consoleErrors).toEqual([]);
  }, 60_000);
});
