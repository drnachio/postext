// The globals the Speech Rule Engine reads as it loads, lent to a web worker
// for the time it takes (#1979). With no `document` the engine takes its
// Node path: it asks `require` for an XML DOM (@xmldom/xmldom) and an XPath
// engine (wicked-good-xpath), reads `process.env`, and wicked-good-xpath's
// build calls itself on `global`. A worker has none of these: they are set
// here, only where missing, and taken back once the engine is in memory, so
// no other code in the worker sees a `process` or a `require`.
//
// This module lends `global` as it is evaluated: ./speechWorker.ts imports
// it before wicked-good-xpath.
import { fetchSpeechRules } from './speechRules.js';

const lent: string[] = [];
const g = globalThis as Record<string, unknown>;

/** Set `globalThis[name]` to `value` unless the runtime has it. */
export function lendGlobal(name: string, value: unknown): void {
  if (name in g) return;
  g[name] = value;
  lent.push(name);
}

/** Take back every global {@link lendGlobal} set. */
export function returnGlobals(): void {
  for (const name of lent.splice(0)) delete g[name];
}

/**
 * Lend what the engine asks for as it loads, with the XML DOM and the XPath
 * engine given (a CommonJS module may come as its `default`): `require`
 * answers with those two and nothing else, since the engine reads no file
 * (it fetches its rules), and `process` holds only the variable that keeps
 * it from looking for its rules on the disk.
 */
export function lendSpeechGlobals(xmldom: unknown, wgx: unknown): void {
  const cjs = (m: unknown, key: string): unknown => ((m as Record<string, unknown>)[key] ? m : (m as { default?: unknown }).default);
  const modules: Record<string, unknown> = { '@xmldom/xmldom': cjs(xmldom, 'DOMParser'), 'wicked-good-xpath': cjs(wgx, 'install') };
  lendGlobal('process', { env: { SRE_JSON_PATH: 'fetched' } });
  lendGlobal('require', (name: string) => modules[name] ?? null);
  fetchSpeechRules();
}

lendGlobal('global', globalThis);
