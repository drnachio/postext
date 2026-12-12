import { describe, it, expect, beforeAll, afterAll, vi } from 'vitest';
// @ts-expect-error -- a Node built-in: the package compiles without @types/node.
import { readFileSync as readFile } from 'node:fs';
import { buildDocument } from '../../pipeline/build.js';
import { createMeasurementCache } from '../../measure/index.js';
import { initMathEngine } from '../../math/index.js';
import { initMathSpeech, mathSpeech, mathSpeechError, setSpeechRuntimeForTests } from '../../math/speech.js';
import { mathAltText } from '../../math/access.js';
import type { PostextConfig } from '../../index.js';

// Spoken alt text in a web worker (#1979): no `document` to parse MathML
// with and no Node `require` for the engine's XML DOM. The engine takes its
// worker path (./speechWorker.ts): an XML DOM and an XPath engine lent for
// the time it loads, its rules fetched.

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

/** The rules on the disk, served as esm.sh would; a language in `missing`
 *  answers 404, as a blocked or unreachable address would fail. */
const readFileSync = readFile as (path: URL, encoding: 'utf8') => string;
const rulesDir = new URL('../../../node_modules/speech-rule-engine/lib/mathmaps/', import.meta.url);
const missing = new Set<string>();
const fetched: string[] = [];
const fakeFetch = async (url: string): Promise<Response> => {
  fetched.push(url);
  const locale = url.match(/\/([a-z]+)\.json$/)?.[1] ?? '';
  if (missing.has(locale)) return new Response('', { status: 404 });
  return new Response(readFileSync(new URL(`${locale}.json`, rulesDir), 'utf8'));
};

const pt = (value: number) => ({ value, unit: 'pt' as const });
const PAGE: PostextConfig = {
  page: { width: pt(400), height: pt(500), margins: { top: pt(20), bottom: pt(20), left: pt(20), right: pt(20) } },
  headings: { levels: [] },
};

beforeAll(async () => {
  vi.stubGlobal('fetch', fakeFetch);
  setSpeechRuntimeForTests('worker');
  await initMathEngine();
}, 60_000);

afterAll(() => {
  vi.unstubAllGlobals();
  setSpeechRuntimeForTests(undefined);
});

describe('speech in a worker with no DOM', () => {
  it('has neither a document nor a require here', () => {
    expect(typeof (globalThis as { document?: unknown }).document).toBe('undefined');
    expect(typeof (globalThis as { require?: unknown }).require).toBe('undefined');
  });

  it('reads a formula aloud, not its TeX, and takes back what it lent', async () => {
    expect(await initMathSpeech('en')).toBe(true);
    expect(mathSpeech('\\frac{a}{b}', false, 'en')).toBe('a over b');
    expect(mathAltText('x^2', false, { altText: 'speech', locale: 'en', style: 'clearspeak' })).toBe('x squared');
    expect(fetched.some((u) => u.endsWith('/en.json'))).toBe(true);
    expect(mathSpeechError()).toBeNull();
    const g = globalThis as { require?: unknown; global?: unknown };
    expect(typeof g.require).toBe('undefined');
  }, 60_000);

  it('speaks another language', async () => {
    expect(await initMathSpeech('es', 'mathspeak')).toBe(true);
    const es = mathSpeech('\\frac{a}{b}', false, 'es', 'mathspeak');
    expect(es).toBeTruthy();
    expect(es).not.toBe('\\frac{a}{b}');
    expect(es).toMatch(/fracción|sobre/);
  }, 60_000);

  it('falls back to the TeX with a warning when its rules do not load', async () => {
    missing.add('de');
    await expect(initMathSpeech('de', 'mathspeak')).rejects.toThrow(/de/);
    expect(mathSpeechError()).toMatch(/de/);
    expect(mathAltText('x^2', false, { altText: 'speech', locale: 'de', style: 'mathspeak' })).toBe('x^2');
    const doc = buildDocument({ markdown: 'Sei $x^2$.' }, { ...PAGE, locale: 'de', math: { altText: 'speech', speech: { style: 'mathspeak' } } }, createMeasurementCache());
    const ws = (doc.contentWarnings ?? []).filter((w) => w.kind === 'math');
    expect(ws.map((w) => w.kind === 'math' && w.problem)).toEqual(['speechFallback']);
  }, 60_000);
});
