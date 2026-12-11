// Key benchmark (#1813): what the layout worker does for Enter, for the
// key that joins the two paragraphs again and for a letter, in a chapter
// laid out inside its book as a host lays it out (the continuation, the
// outline and the citations the book's chain gives it, the editing
// layout, the worker's tapes). For each key it prints the build's time,
// its passes, the time outside them by stage (`util/perfTap.ts`) and what
// the tapes did.
//
//   bun scripts/bench-keys.ts [--chapter N] [--rounds N] [--rest N] [--alone] [--no-outline] [--locale L] <book> [<book> …]
//
// `--chapter`: the chapter (1-based; the longest when left out).
// `--rest`: the pages under which the tapes rest (24, the worker's).
// `--alone`: the chapter without what its book gives it.
// `--no-outline`: without the book's outline, as a host that gives none
// with the editing build (a chapter with a contents block then takes a
// round more).
//
// The times are Bun's on the shaper of the command line: the passes a
// build takes and what the tapes did are the worker's, the milliseconds
// are not Chrome's (`e2e/keys.mjs` of `postext-viewer` measures those).

import { buildDocument, createLayoutTapes, createMeasurementCache, type PostextContent } from 'postext';
import { buildBundleParallel, layOutChapter, type ChapterLayoutJob } from 'postext/bundle';
import { Options } from '../src/args';
import { prepareEngines, shapedAsMeasured } from '../src/layout';
import { Reporter } from '../src/log';
import { openBook } from '../src/session';

const argv = process.argv.slice(2);
let rounds = 6;
let chapter: number | undefined;
let rest = 24;
let alone = false;
let noOutline = false;
/** The edition of a book in several languages (its first when left out). */
let locale: string | undefined;
const books: string[] = [];
for (let i = 0; i < argv.length; i++) {
  if (argv[i] === '--rounds') rounds = Number(argv[++i]);
  else if (argv[i] === '--chapter') chapter = Number(argv[++i]) - 1;
  else if (argv[i] === '--rest') rest = Number(argv[++i]);
  else if (argv[i] === '--alone') alone = true;
  else if (argv[i] === '--locale') locale = argv[++i];
  else if (argv[i] === '--no-outline') noOutline = true;
  else books.push(argv[i]!);
}

process.env.DISABLE_SYSTEM_FONTS_LOAD = '1';
await import('../src/env');

const PARAGRAPH_LINE = /^[\p{L}\p{N}«“"¿¡(]/u;

/** The paragraph line nearest `share` that stands between two blank
 *  lines: its index among the lines of `markdown`. */
function lineAt(lines: string[], share: number): number | undefined {
  const body = lines[0] === '---' ? lines.indexOf('---', 1) + 1 : 0;
  const candidates = lines.map((l, i) => (i >= body && PARAGRAPH_LINE.test(l) && l.length > 200 && (lines[i + 1] ?? '') === '' && (lines[i - 1] ?? '') === '' ? i : -1)).filter((i) => i >= 0);
  return candidates.length > 0 ? candidates[Math.min(candidates.length - 1, Math.floor(candidates.length * share))] : undefined;
}

const median = (xs: number[]): number => [...xs].sort((a, b) => a - b)[Math.floor(xs.length / 2)] ?? 0;
const ms = (x: number): string => x.toFixed(1);

async function forBook(path: string): Promise<void> {
  const opts = new Options(locale ? { locale } : {});
  const reporter = new Reporter('quiet', true);
  const { book } = await openBook({ command: 'check', inputs: [path], opts, reporter });
  await prepareEngines(book.chapters.map((c) => c.markdown), book, reporter);
  const config = shapedAsMeasured(book.config);
  const bookCache = createMeasurementCache();
  const jobs: ChapterLayoutJob[] = [];
  const docs = await buildBundleParallel({ chapters: book.chapters, config, resources: book.resources, ...(book.start ? { start: book.start } : {}) }, {
    cache: bookCache,
    layOutChapters: async (asked) => asked.map((job) => {
      jobs[job.index] = job;
      return layOutChapter(job, { config, resources: book.resources, cache: bookCache });
    }),
  });
  let at = chapter ?? 0;
  if (chapter === undefined) docs.forEach((d, i) => { if (d.pages.length > docs[at]!.pages.length) at = i; });
  const job = jobs[at]!;
  const cache = createMeasurementCache();
  const tapes = createLayoutTapes({ restBelowPages: rest });
  let markdown = job.markdown;
  const content = (): PostextContent => (alone
    ? { markdown, resources: book.resources, editing: true }
    : {
      markdown, metadata: job.metadata, resources: book.resources, editing: true,
      ...(job.continuation ? { continuation: job.continuation } : {}),
      ...(job.outline && !noOutline ? { outline: job.outline } : {}),
      ...(job.citations ? { citations: job.citations } : {}),
      ...(job.laterPageIds ? { laterPageIds: job.laterPageIds } : {}),
    });
  interface Sample { total: number; passes: number[]; stages: Record<string, number>; started: number[]; reasons: string[]; kept: number; taken: number }
  const build = (): Sample => {
    const stages: Record<string, number> = {};
    const passes: number[] = [];
    const perf = globalThis as { __postextPerfTap?: (stage: string, ms: number) => void };
    perf.__postextPerfTap = (stage, took) => { stages[stage] = (stages[stage] ?? 0) + took; };
    const t0 = performance.now();
    buildDocument(content(), config, cache, { tapes, onPass: (info) => { passes.push(info.ms); } });
    const total = performance.now() - t0;
    delete perf.__postextPerfTap;
    const s = tapes.stats;
    return { total, passes, stages, started: [...s.startedAt], reasons: [...s.reasons], kept: s.pagesKept.reduce((a, b) => a + (b ?? 0), 0), taken: s.pagesTaken.reduce((a, b) => a + (b ?? 0), 0) };
  };
  const first = build();
  build();
  process.stdout.write(`\n${book.name}, chapter ${at + 1}${alone ? ' alone' : ' in its book'}: ${docs[at]!.pages.length} pages, ${markdown.length} characters; first build ${ms(first.total)} ms in ${first.passes.length} passes (${first.passes.map(ms).join(' ')})\n`);
  for (const share of [0.2, 0.5, 0.8]) {
    const samples: Record<string, Sample[]> = { enter: [], join: [], letter: [] };
    for (let round = 0; round < rounds; round++) {
      const lines = markdown.split('\n');
      const n = lineAt(lines, share);
      if (n === undefined) break;
      const line = lines[n]!;
      const cut = line.indexOf(' ', Math.floor(line.length / 2));
      const before = markdown;
      lines.splice(n, 1, line.slice(0, cut), '', line.slice(cut + 1));
      markdown = lines.join('\n');
      samples.enter!.push(build());
      markdown = before;
      samples.join!.push(build());
      const typed = before.split('\n');
      typed[n] = `${line.slice(0, cut)}e${line.slice(cut)}`;
      markdown = typed.join('\n');
      samples.letter!.push(build());
    }
    for (const [key, list] of Object.entries(samples)) {
      if (list.length === 0) continue;
      const mid = list.find((s) => s.total === median(list.map((x) => x.total)))!;
      const inPasses = mid.passes.reduce((a, b) => a + b, 0);
      const outside = ['build.before', 'post.warnings', 'post.marks', 'post.fonts', 'post.config'].map((k) => `${k} ${ms(mid.stages[k] ?? 0)}`).join(', ');
      const inside = ['pass.config', 'pass.pageSetup', 'pass.contentSetup', 'pass.wiring', 'pass.blocks', 'pass.finish'].map((k) => `${k.slice(5)} ${ms(mid.stages[k] ?? 0)}`).join(', ');
      process.stdout.write(`  ${key.padEnd(6)} at ${share}: ${ms(mid.total).padStart(6)} ms (min ${ms(Math.min(...list.map((s) => s.total)))}), ${mid.passes.length} passes ${ms(inPasses)} ms (${mid.passes.map(ms).join(' ')}), outside ${ms(mid.total - inPasses)}\n`);
      process.stdout.write(`           ${outside}; rounds ${ms(mid.stages['build.rounds'] ?? 0)}\n           in the passes: ${inside}\n`);
      process.stdout.write(`           started at ${mid.started.join(' ') || '-'}; kept ${mid.kept}, taken ${mid.taken}${mid.reasons.some(Boolean) ? `; ${[...new Set(mid.reasons.filter(Boolean))].join('; ')}` : ''}\n`);
    }
  }
}
for (const path of books) await forBook(path);
