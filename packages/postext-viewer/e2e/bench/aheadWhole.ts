// Whole builds of Enter and the join on the page's thread (#1847): a build
// of the whole chapter against one that starts from the tapes of the build
// before, at places through the chapter.
import { buildDocument, createLayoutAhead, createLayoutTapes, createMeasurementCache, type LayoutTapes, type VDTDocument } from 'postext';
import { config, markdown, query, resources } from '../keysBook.js';

const content = { resources, editing: true };
const cache = createMeasurementCache();
const doc: VDTDocument = buildDocument({ ...content, markdown }, config, cache);
const rounds = Number(query.get('rounds') ?? 7);

/** A place before a word in the middle of a paragraph line on each page. */
const places: { page: number; at: number }[] = [];
let offset = 0;
for (const line of markdown.split('\n')) {
  if (/^[\p{L}\p{N}]/u.test(line) && line.length > 60) {
    const at = offset + line.indexOf(' ', Math.floor(line.length / 2));
    const block = doc.blocks.find((b) => b.type === 'paragraph' && (b.sourceStart ?? Infinity) <= at && at <= (b.sourceEnd ?? -1));
    if (block && !places.some((p) => p.page === block.pageIndex)) places.push({ page: block.pageIndex, at });
  }
  offset += line.length + 1;
}

const median = (xs: number[]): number => [...xs].sort((a, b) => a - b)[Math.floor(xs.length / 2)]!;
const tapesOf = (): LayoutTapes => createLayoutTapes();
const build = (text: string, tapes?: LayoutTapes): VDTDocument => buildDocument({ ...content, markdown: text }, config, cache, tapes ? { tapes } : undefined);

const rows: unknown[] = [];
const profile = query.get('profile');
if (query.get('shared')) {
  const at = places[3]!.at;
  const after = `${markdown.slice(0, at)}\n\n${markdown.slice(at)}`;
  const a = build(markdown); const b = build(after);
  const segsA = new Set<unknown>(); let lines = 0, frozen = 0;
  for (const bl of a.blocks) for (const l of bl.lines) if (l.segments) { segsA.add(l.segments); lines++; if (Object.isFrozen(l.segments)) frozen++; }
  let shared = 0, total = 0, segShared = 0, segTotal = 0;
  const segA = new Set<unknown>(); for (const bl of a.blocks) for (const l of bl.lines) for (const s of l.segments ?? []) segA.add(s);
  for (const bl of b.blocks) for (const l of bl.lines) { if (l.segments) { total++; if (segsA.has(l.segments)) shared++; } for (const s of l.segments ?? []) { segTotal++; if (segA.has(s)) segShared++; } }
  (window as unknown as { result: unknown }).result = [{ k: `lines ${lines} frozen ${frozen} segments arrays shared ${shared}/${total} segment objects shared ${segShared}/${segTotal}`, v: 0 }];
  throw new Error('shared');
}
if (query.get('ab')) {
  const out: unknown[] = [];
  for (const { page, at } of places) {
    const after = `${markdown.slice(0, at)}\n\n${markdown.slice(at)}`;
    const base: number[] = []; const lean: number[] = []; const joinBase: number[] = []; const joinLean: number[] = [];
    for (let r = 0; r < rounds; r++) {
      for (const [text, a, b] of [[after, base, lean], [markdown, joinBase, joinLean]] as const) {
        let t = performance.now(); buildDocument({ ...content, markdown: text }, config, cache); a.push(performance.now() - t);
        t = performance.now(); buildDocument({ ...content, markdown: text }, config, cache, { warnings: false }); b.push(performance.now() - t);
      }
    }
    out.push({ page, of: doc.pages.length, base: median(base), lean: median(lean), joinBase: median(joinBase), joinLean: median(joinLean) });
  }
  (window as unknown as { result: unknown }).result = out;
  throw new Error('ab');
}
if (query.get('aheadStages')) {
  const ahead = createLayoutAhead({ content, config, budget: 1e6 });
  const sums = new Map<string, number>();
  const tap = (stage: string, ms: number) => sums.set(stage, (sums.get(stage) ?? 0) + ms);
  const n = 60;
  for (let warm = 0; warm < 2; warm++) for (let r = 0; r < n; r++) {
    const { at } = places[r % places.length]!;
    ahead.edit(doc, markdown, { start: at, end: at, text: '' });
    (globalThis as { __postextPerfTap?: unknown }).__postextPerfTap = warm ? tap : undefined;
    const t = performance.now();
    ahead.edit(doc, markdown, { start: at, end: at, text: '\n\n' });
    if (warm) tap('EDIT', performance.now() - t);
    (globalThis as { __postextPerfTap?: unknown }).__postextPerfTap = undefined;
  }
  (window as unknown as { result: unknown }).result = [...sums].map(([k, v]) => ({ k, v: v / n }));
  throw new Error('aheadStages');
}
if (query.get('ahead')) {
  const out: unknown[] = [];
  for (const { page, at } of places) {
    const ahead = createLayoutAhead({ content, config, budget: 1e6 });
    const after = `${markdown.slice(0, at)}\n\n${markdown.slice(at)}`;
    const afterDoc = build(after);
    const enter: number[] = []; const join: number[] = []; const plain: number[] = []; let whole = 0;
    for (let r = 0; r < rounds; r++) {
      ahead.edit(doc, markdown, { start: at, end: at, text: '' });
      let t = performance.now();
      const e = ahead.edit(doc, markdown, { start: at, end: at, text: '\n\n' });
      enter.push(performance.now() - t);
      if (e.whole) whole++;
      ahead.edit(afterDoc, after, { start: at, end: at, text: '' });
      t = performance.now();
      ahead.edit(afterDoc, after, { start: at, end: at + 2, text: '' });
      join.push(performance.now() - t);
      t = performance.now(); build(after); plain.push(performance.now() - t);
    }
    out.push({ page, of: doc.pages.length, enter: median(enter), join: median(join), plain: median(plain), whole, keys: [...enter, ...join] });
  }
  (window as unknown as { result: unknown }).result = out;
  throw new Error('ahead');
}
if (query.get('stages')) {
  const mid = places[Math.floor(places.length / 2)]!.at;
  const after = `${markdown.slice(0, mid)}\n\n${markdown.slice(mid)}`;
  for (let r = 0; r < 3; r++) build(after);
  const sums = new Map<string, number>();
  (globalThis as { __postextPerfTap?: unknown }).__postextPerfTap = (stage: string, ms: number) => sums.set(stage, (sums.get(stage) ?? 0) + ms);
  let n = 0; const t = performance.now();
  for (; n < 20; n++) { build(after); build(markdown); }
  sums.set('TOTAL', performance.now() - t);
  (window as unknown as { result: unknown }).result = [...sums].map(([k, v]) => ({ k, v: v / (2 * n) }));
  throw new Error('staged');
}
if (profile) {
  for (let r = 0; r < 3; r++) build(markdown);
  await new Promise((r) => setTimeout(r, 50));
  (window as unknown as { go: boolean }).go = true;
  await new Promise<void>((resolve) => { const wait = () => ((window as unknown as { started?: boolean }).started ? resolve() : setTimeout(wait, 20)); wait(); });
  if (profile === 'ahead') {
    const ahead = createLayoutAhead({ content, config, budget: 1e6 });
    for (let r = 0; r < 40; r++) {
      const { at } = places[r % places.length]!;
      ahead.edit(doc, markdown, { start: at, end: at, text: '' });
      ahead.edit(doc, markdown, { start: at, end: at, text: '\n\n' });
    }
  } else if (profile === 'resume') {
    const at = places[places.length - 3]!.at;
    const after = `${markdown.slice(0, at)}\n\n${markdown.slice(at)}`;
    const tapes = tapesOf();
    build(markdown, tapes);
    for (let r = 0; r < 10; r++) { build(after, tapes); build(markdown, tapes); }
  } else for (let r = 0; r < 20; r++) build(markdown, profile === 'record' ? tapesOf() : undefined);
  (window as unknown as { result: unknown }).result = [];
  throw new Error('profiled');
}
for (let r = 0; r < 2; r++) build(markdown);
for (const { page, at } of places) {
  const after = `${markdown.slice(0, at)}\n\n${markdown.slice(at)}`;
  const plain: number[] = [];
  const taped: number[] = [];
  const join: number[] = [];
  const record: number[] = [];
  let stats: unknown;
  for (let r = 0; r < rounds; r++) {
    let t = performance.now();
    build(after);
    plain.push(performance.now() - t);
    const tapes = tapesOf();
    t = performance.now();
    build(markdown, tapes);
    record.push(performance.now() - t);
    t = performance.now();
    build(after, tapes);
    taped.push(performance.now() - t);
    stats = structuredClone(tapes.stats);
    t = performance.now();
    build(markdown, tapes);
    join.push(performance.now() - t);
  }
  rows.push({ page, of: doc.pages.length, plain: median(plain), record: median(record), enter: median(taped), join: median(join), stats });
}
(window as unknown as { result: unknown }).result = rows;
