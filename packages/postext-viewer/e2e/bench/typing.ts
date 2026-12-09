// Enter and the join laid out ahead as a host types (#1880): the worker lays
// the chapter out, a layout ahead with the default budget is readied where
// the caret rests, at idle moments, and Enter and the join are pressed at a
// place on each page. The page's thread starts cold: it has built nothing,
// and the maths engine starts when a whole build first needs it.
import { buildDocument, createLayoutAhead, createMeasurementCache, initMathEngine, type VDTDocument } from 'postext';
import { config, markdown, query, resources, worker } from '../keysBook.js';

const content = { resources, editing: true };
const rounds = Number(query.get('rounds') ?? 5);
const rest = Number(query.get('rest') ?? 200);
const layOut = (text: string): Promise<VDTDocument> => worker.build({ ...content, markdown: text }, config) as Promise<VDTDocument>;
const idle = (ms: number): Promise<void> => new Promise((resolve) => setTimeout(resolve, ms));

// `builds=N`: N whole builds timed on the page's thread with one
// measurement cache, the maths engine started, and nothing else.
const builds = Number(query.get('builds') ?? 0);
if (builds) {
  await initMathEngine();
  const cache = createMeasurementCache();
  const times: number[] = [];
  for (let i = 0; i < builds; i++) {
    const t = performance.now();
    buildDocument({ ...content, markdown }, config, cache, { warnings: false });
    times.push(performance.now() - t);
    await idle(50);
  }
  (window as unknown as { result: unknown }).result = { times };
  throw new Error('builds');
}

const doc = await layOut(markdown);
/** A place before a word in the middle of a paragraph line on each page. */
const places: number[] = [];
const pagesTaken = new Set<number>();
let offset = 0;
for (const line of markdown.split('\n')) {
  if (/^[\p{L}\p{N}]/u.test(line) && line.length > 60) {
    const at = offset + line.indexOf(' ', Math.floor(line.length / 2));
    const block = doc.blocks.find((b) => b.type === 'paragraph' && (b.sourceStart ?? Infinity) <= at && at <= (b.sourceEnd ?? -1));
    if (block && !pagesTaken.has(block.pageIndex)) { pagesTaken.add(block.pageIndex); places.push(at); }
  }
  offset += line.length + 1;
}
const afters = await Promise.all(places.map((at) => layOut(`${markdown.slice(0, at)}\n\n${markdown.slice(at)}`)));

const ahead = createLayoutAhead({ content, config });
const reasons = new Map<string, number>();
let keys = 0; let whole = 0; const ms: number[] = [];
const press = (shown: VDTDocument, text: string, edit: { start: number; end: number; text: string }): void => {
  const t = performance.now();
  const result = ahead.edit(shown, text, edit);
  ms.push(performance.now() - t);
  keys++;
  if (result.document) whole += result.whole ? 1 : 0;
  const why = result.document ? (result.whole ? 'whole' : 'column') : result.refused!;
  reasons.set(why, (reasons.get(why) ?? 0) + 1);
};
for (let r = 0; r < rounds; r++) {
  for (const [i, at] of places.entries()) {
    const after = `${markdown.slice(0, at)}\n\n${markdown.slice(at)}`;
    // The caret rests: readied at each idle moment.
    for (let k = 0; k < 3; k++) { ahead.edit(doc, markdown, { start: at, end: at, text: '' }); await idle(rest / 3); }
    press(doc, markdown, { start: at, end: at, text: '\n\n' });
    for (let k = 0; k < 3; k++) { ahead.edit(afters[i]!, after, { start: at, end: at, text: '' }); await idle(rest / 3); }
    press(afters[i]!, after, { start: at, end: at + 2, text: '' });
  }
}
ms.sort((a, b) => a - b);
(window as unknown as { result: unknown }).result = { pages: doc.pages.length, places: places.length, keys, whole, reasons: Object.fromEntries(reasons), median: ms[Math.floor(ms.length / 2)], p95: ms[Math.floor(ms.length * 0.95)] };
