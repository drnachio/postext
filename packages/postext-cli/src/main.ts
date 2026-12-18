// postext: the command line. With no arguments it prints the help.
import { CliError, Options, parseArgs, UsageError } from './args';
import { COMMANDS, commandOptions, findCommand, GLOBAL_OPTIONS, VARIANT_COMMANDS } from './commands';
import { commandHelp, mainHelp } from './help';
import { writeStdout } from './io';
import { writeFileSync } from 'node:fs';
import { Reporter, setColor, style } from './log';
import { formatReport, reportTargets } from './ci/reportFormats';
import { ENGINE_VERSION, VERSION } from './version';
import { asksForVariants } from './variants/plan';
import { applyFailPolicy, FAIL_POLICY_COMMANDS, failOnOf } from './failPolicy';

function closest(name: string): string | undefined {
  const distance = (a: string, b: string) => {
    const d = Array.from({ length: a.length + 1 }, (_, i) => [i, ...Array(b.length).fill(0)]);
    for (let j = 1; j <= b.length; j++) d[0]![j] = j;
    for (let i = 1; i <= a.length; i++) for (let j = 1; j <= b.length; j++) {
      d[i]![j] = Math.min(d[i - 1]![j]! + 1, d[i]![j - 1]! + 1, d[i - 1]![j - 1]! + (a[i - 1] === b[j - 1] ? 0 : 1));
    }
    return d[a.length]![b.length]!;
  };
  const best = COMMANDS.map((c) => ({ name: c.name, d: distance(name, c.name) })).sort((x, y) => x.d - y.d)[0];
  return best && best.d <= 3 ? best.name : undefined;
}

async function main(argv: string[]): Promise<number> {
  const [first, ...rest] = argv;
  if (first === undefined) {
    await writeStdout(`${mainHelp()}\n`);
    return 0;
  }
  if (first === '--version' || first === '-v' || first === 'version') {
    await writeStdout(`postext ${VERSION} (engine ${ENGINE_VERSION}, ${process.platform}-${process.arch})\n`);
    return 0;
  }
  if (first === '--help' || first === '-h' || first === 'help') {
    const topic = first === 'help' ? rest[0] : undefined;
    const spec = topic ? findCommand(topic) : undefined;
    if (topic && !spec) throw new UsageError(`Unknown command "${topic}"`);
    await writeStdout(`${spec ? commandHelp(spec) : mainHelp()}\n`);
    return 0;
  }
  if (first.startsWith('-')) {
    // Global options before the command: only the colour switch makes sense there.
    const parsed = parseArgs([first], GLOBAL_OPTIONS);
    setColor(new Options(parsed.options).flag('color'));
    return main(rest);
  }
  const spec = findCommand(first);
  if (!spec) {
    const hint = closest(first);
    throw new UsageError(`Unknown command "${first}"${hint ? ` — did you mean "${hint}"?` : ''}`);
  }
  const parsed = parseArgs(rest, commandOptions(spec));
  const opts = new Options(parsed.options);
  setColor(opts.flag('color'));
  if (opts.flag('help')) {
    await writeStdout(`${commandHelp(spec)}\n`);
    return 0;
  }
  if (opts.flag('version')) {
    await writeStdout(`postext ${VERSION} (engine ${ENGINE_VERSION})\n`);
    return 0;
  }
  const reports = reportTargets(opts.string('report-format'), opts.string('report-file'));
  if (typeof reports === 'string') throw new UsageError(reports);
  const json = opts.flag('json') === true || reports.some((r) => r.format === 'json' && !r.file);
  const level = opts.flag('quiet') ? 'quiet' : opts.flag('verbose') ? 'verbose' : 'normal';
  const reporter = new Reporter(level, json);
  const started = performance.now();
  let error: unknown;
  try {
    // Skia and the canvas globals load only for the commands that measure
    // or paint text (help or unpack start without them).
    const loading = performance.now();
    // The book's fonts only, never the computer's: the same book must break
    // the same way on every machine (and scanning them costs time).
    if (spec.canvas) {
      process.env.DISABLE_SYSTEM_FONTS_LOAD = '1';
      await import('./env');
    }
    reporter.timings.canvas = Math.round(performance.now() - loading);
    const mod = await spec.run();
    reporter.timings.load = Math.round(performance.now() - loading);
    const ctx = { command: spec.name, inputs: parsed.positionals, opts, reporter };
    // Every variant of the book, each to its own files (#1984).
    // `html --switcher` writes them all on one page (#1986).
    const onePage = spec.name === 'html' && opts.flag('switcher') === true;
    // A bad --fail-on is told before the book is laid out (#2426).
    const failPolicy = FAIL_POLICY_COMMANDS.has(spec.name);
    if (failPolicy || spec.name === 'check') failOnOf(opts);
    if (VARIANT_COMMANDS.has(spec.name) && asksForVariants(opts) && !onePage) await (await import('./variants/run')).runVariants(ctx, mod.default);
    else await mod.default(ctx);
    if (failPolicy) applyFailPolicy(opts, reporter);
  } catch (err) {
    error = err;
  }
  reporter.timings.total = Math.round(performance.now() - started);
  const code = error ? (error instanceof UsageError ? 2 : error instanceof CliError ? error.exitCode : 1) : reporter.exitCode;
  if (json) {
    const report = {
      ok: code === 0,
      command: spec.name,
      version: VERSION,
      ...reporter.data,
      outputs: reporter.outputs,
      warnings: reporter.warnings,
      timings: reporter.timings,
      ...(error ? { error: (error as Error).message } : {}),
      exitCode: code,
    };
    await writeStdout(`${JSON.stringify(report, null, 2)}\n`);
  }
  for (const { format, file } of reports) {
    if (format === 'json' && !file) continue;
    const text = format === 'json'
      ? `${JSON.stringify({ ok: code === 0, command: spec.name, version: VERSION, ...reporter.data, outputs: reporter.outputs, warnings: reporter.warnings, exitCode: code }, null, 2)}\n`
      : formatReport(format, reporter.warnings, { command: spec.name, version: VERSION, ...(opts.string('path-prefix') ? { prefix: opts.string('path-prefix')! } : {}) });
    if (file) writeFileSync(file, text);
    else await writeStdout(text);
  }
  if (error) {
    if (!json || level !== 'quiet') printError(error, spec.name, level === 'verbose');
  }
  return code;
}

function printError(err: unknown, command: string | undefined, verbose: boolean): void {
  const message = err instanceof Error ? err.message : String(err);
  process.stderr.write(`${style.red('error')} ${message}\n`);
  if (err instanceof UsageError) process.stderr.write(`Run "postext help${command ? ` ${command}` : ''}" for the options.\n`);
  else if (!(err instanceof CliError) && verbose && err instanceof Error && err.stack) process.stderr.write(`${style.dim(err.stack)}\n`);
}

main(process.argv.slice(2))
  .then((code) => process.exit(code))
  .catch((err) => {
    printError(err, undefined, process.argv.includes('--verbose'));
    process.exit(err instanceof UsageError ? 2 : err instanceof CliError ? err.exitCode : 1);
  });
