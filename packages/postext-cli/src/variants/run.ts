// Every version of a book in one run (#1984): `--all-variants` (or
// `--variants a,b`) on pdf, html, epub, jats, bits and build. The book is
// read once and its faces resolved once; each variant is laid out with
// the paragraphs measured for the ones before it (one after another, the
// default) or on a thread of its own (`--jobs N`), and written to its own
// files. A variant that fails does not stop the others: the run ends with
// the table of them all and a non-zero exit code.

import { createMeasurementCache } from 'postext';
import { CliError, Options, UsageError, type OptionValue } from '../args';
import { applyConditionOptions } from '../conditions';
import type { CommandContext, Preloaded } from '../context';
import type { FontSet } from '../fonts';
import { loadBook, type Book } from '../input';
import { formatBytes, Reporter, style, type OutputRecord, type Warning } from '../log';
import { bookFonts, defaultOutput } from '../session';
import { checkDistinct, chosenVariants, variantOptions } from './plan';
import type { VariantDone, VariantJob } from './worker';

type Run = (ctx: CommandContext) => Promise<void>;

const BUILD_TARGETS = ['pdf', 'html', 'epub', 'images', 'docx', 'idml', 'jats', 'bits', 'brf'] as const;
const EXTENSION: Record<string, string> = { pdf: '.pdf', html: '.html', epub: '.epub' };

export interface VariantResult {
  variant: string;
  ok: boolean;
  outputs: OutputRecord[];
  warnings: Warning[];
  pages?: number;
  exitCode: number;
  ms: number;
  error?: string;
}

/** The options of `command` that name a file, with the path each one
 *  takes when not given (undefined: not asked for). */
function outputsOf(ctx: CommandContext, book: Book): Record<string, string | undefined> {
  const { command, opts } = ctx;
  if (command === 'build') return Object.fromEntries(BUILD_TARGETS.map((t) => [t, opts.string(t)]));
  const ext = EXTENSION[command] ?? (opts.string('package') ? '.zip' : '.xml');
  return { out: opts.string('out') ?? defaultOutput(ctx, book, ext), ...(command === 'jats' ? { crossref: opts.string('crossref') } : {}) };
}

/** Whether the command paints or measures text (and needs the faces). */
function needsFonts(ctx: CommandContext): boolean {
  const { command, opts } = ctx;
  if (command === 'jats' || command === 'bits') return opts.flag('with-pdf') === true;
  if (command === 'build') return BUILD_TARGETS.some((t) => t !== 'jats' && t !== 'bits' && t !== 'brf' && opts.string(t) !== undefined);
  return true;
}

function without(values: Record<string, OptionValue>, keys: readonly string[]): Record<string, OptionValue> {
  return Object.fromEntries(Object.entries(values).filter(([k]) => !keys.includes(k)));
}

/** One variant on this thread, with what the others share. */
async function runHere(ctx: CommandContext, run: Run, variant: string, options: Record<string, OptionValue>, shared: { book: Book; fonts?: FontSet; cache: Preloaded['cache'] }): Promise<VariantResult> {
  const reporter = new Reporter(ctx.reporter.level, ctx.reporter.json, true);
  const config = applyConditionOptions(shared.book.config, variant, ctx.opts.list('when'), ctx.opts.list('var'));
  const preloaded: Preloaded = { book: { ...shared.book, config }, cache: shared.cache, ...(shared.fonts ? { fonts: shared.fonts } : {}) };
  const started = performance.now();
  let error: string | undefined;
  try {
    await run({ command: ctx.command, inputs: ctx.inputs, opts: new Options(options), reporter, preloaded });
  } catch (err) {
    error = err instanceof Error ? err.message : String(err);
  }
  shared.fonts ??= preloaded.fonts;
  return {
    variant,
    ok: error === undefined,
    outputs: reporter.outputs,
    warnings: reporter.warnings,
    ...(typeof reporter.data.pages === 'number' ? { pages: reporter.data.pages } : {}),
    exitCode: reporter.exitCode,
    ms: Math.round(performance.now() - started),
    ...(error !== undefined ? { error } : {}),
  };
}

/** One variant on a thread of its own, which reads the book again (its
 *  faces come from the cache the first reading filled). Undefined when the
 *  thread cannot be started: the variant is built here instead. */
function runOnThread(ctx: CommandContext, variant: string, options: Record<string, OptionValue>): Promise<VariantResult | undefined> {
  const started = performance.now();
  return new Promise((resolve) => {
    let worker: Worker;
    try {
      worker = new Worker(new URL('./worker.ts', import.meta.url).href);
    } catch {
      resolve(undefined);
      return;
    }
    let settled = false;
    const finish = (result: VariantResult | undefined) => {
      if (settled) return;
      settled = true;
      worker.terminate();
      resolve(result);
    };
    worker.addEventListener('error', () => finish(undefined));
    worker.addEventListener('message', (event: MessageEvent<VariantDone>) => {
      const done = event.data;
      finish({
        variant,
        ok: done.error === undefined,
        outputs: done.outputs,
        warnings: done.warnings,
        ...(done.pages !== undefined ? { pages: done.pages } : {}),
        exitCode: done.exitCode,
        ms: Math.round(performance.now() - started),
        ...(done.error !== undefined ? { error: done.error } : {}),
      });
    });
    worker.postMessage({ command: ctx.command, inputs: ctx.inputs, options } satisfies VariantJob);
  });
}

/** A variant's warnings and files in the run's report, tagged with it. */
function merge(reporter: Reporter, r: VariantResult): void {
  for (const w of r.warnings) reporter.warn({ ...w, message: `[${r.variant}] ${w.message}`, data: { ...(w.data ?? {}), variant: r.variant } });
  for (const o of r.outputs) reporter.output({ ...o, bookVariant: r.variant });
  if (r.error !== undefined) reporter.warn({ kind: 'variantFailed', severity: 'error', message: `[${r.variant}] ${r.error}`, data: { variant: r.variant } });
}

function summary(results: readonly VariantResult[]): string[] {
  const width = Math.max(7, ...results.map((r) => r.variant.length));
  const rows = [`${style.bold('variant'.padEnd(width))}  ${style.bold('pages'.padStart(5))}  ${style.bold('warnings'.padStart(8))}  ${style.bold('time'.padStart(8))}  ${style.bold('files')}`];
  for (const r of results) {
    const files = r.ok
      ? r.outputs.filter((o) => o.path !== '-').map((o) => `${o.path}${o.bytes !== undefined ? ` ${style.dim(`(${formatBytes(o.bytes)})`)}` : ''}`).join(', ')
      : style.red(`failed: ${r.error}`);
    rows.push(`${r.variant.padEnd(width)}  ${(r.pages !== undefined ? String(r.pages) : '-').padStart(5)}  ${String(r.warnings.length).padStart(8)}  ${`${r.ms} ms`.padStart(8)}  ${files}`);
  }
  return rows;
}

export async function runVariants(ctx: CommandContext, run: Run): Promise<void> {
  const { opts, reporter } = ctx;
  if (opts.has('variant')) throw new UsageError('--variant builds one version; --all-variants and --variants build several: say one of them');
  if (ctx.command === 'build') {
    if (opts.flag('watch')) throw new UsageError('--watch rebuilds one version: leave --all-variants out, or pick it with --variant');
    if (!BUILD_TARGETS.some((t) => opts.string(t))) throw new UsageError('Say what to write: --pdf, --html, --epub, --images, --docx, --idml, --jats, --bits and/or --brf');
  }
  const jobs = opts.number('jobs', 1);
  if (!Number.isInteger(jobs) || jobs < 1) throw new UsageError(`--jobs takes a whole number from 1 (got ${jobs})`);
  // The book as written: each variant's version is made from it.
  const plain = new Options(without(opts.values, ['variant', 'when', 'var']));
  const book = await reporter.time('read', () => loadBook(ctx.inputs, plain, reporter));
  const variants = chosenVariants(book.config, opts);
  // A --when or --var that does not apply fails here, before any file.
  for (const v of variants) applyConditionOptions(book.config, v, opts.list('when'), opts.list('var'));
  reporter.data.book = { name: book.name, id: book.id, locale: book.locale, chapters: book.chapters.length };
  const outputs = outputsOf(ctx, book);
  const plans = variants.map((variant) => ({ variant, options: variantOptions(opts.values, variant, outputs) }));
  checkDistinct(new Map(plans.map((p) => [p.variant, Object.keys(outputs).filter((k) => outputs[k] !== undefined).map((k) => String(p.options[k]))])));
  const shared: { book: Book; fonts?: FontSet; cache: Preloaded['cache'] } = { book, cache: createMeasurementCache() };
  if (needsFonts(ctx)) shared.fonts = await bookFonts({ ...ctx, opts: plain }, book);
  const lanes = Math.min(jobs, plans.length);
  reporter.info(`${book.name}: ${plans.length} variants (${variants.join(', ')})${lanes > 1 ? `, ${lanes} at once` : ''}`);

  const results: VariantResult[] = new Array(plans.length);
  let next = 0;
  const lane = async () => {
    while (next < plans.length) {
      const i = next++;
      const { variant, options } = plans[i]!;
      const result = (lanes > 1 ? await runOnThread(ctx, variant, options) : undefined) ?? await runHere(ctx, run, variant, options, shared);
      results[i] = result;
      reporter.timings[`variant.${variant}`] = result.ms;
      merge(reporter, result);
    }
  };
  await Promise.all(Array.from({ length: lanes }, lane));

  for (const row of summary(results)) reporter.info(row);
  reporter.data.variants = results.map((r) => ({
    variant: r.variant,
    ok: r.ok,
    ...(r.pages !== undefined ? { pages: r.pages } : {}),
    outputs: r.outputs.map(({ kind, path, bytes, pages }) => ({ kind, path, ...(bytes !== undefined ? { bytes } : {}), ...(pages !== undefined ? { pages } : {}) })),
    warnings: r.warnings.length,
    errors: r.warnings.filter((w) => w.severity === 'error').length,
    ms: r.ms,
    ...(r.error !== undefined ? { error: r.error } : {}),
  }));
  reporter.exitCode = Math.max(reporter.exitCode, ...results.map((r) => r.exitCode));
  const failed = results.filter((r) => !r.ok);
  if (failed.length > 0) throw new CliError(`${failed.length} of ${results.length} variants failed: ${failed.map((r) => r.variant).join(', ')}`);
}
