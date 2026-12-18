// postext diagram (#2033): draw one diagram (or every one of a book) in the
// book's design, at the width of its column, cropped, as SVG, PDF or a
// picture, and report its check: the scale it is set at, its smallest
// stroke and word, its alt text and nodes, and its warnings, in the schema
// `postext check` uses. No book layout, no browser.

import { watch, type FSWatcher } from 'node:fs';
import { extname, join, resolve, sep } from 'node:path';
import { collectConfigWarnings, dimensionToPx, formatWarning, readNudgeAttr, renderDiagramFor, type ConfigWarning, type PostextConfig, type DiagramProblem, type DiagramWidthContext, type Dimension, type DimensionUnit, type StandaloneDiagram } from 'postext';
import { UsageError, type Options } from '../args';
import type { CommandContext } from '../context';
import { resolveFonts, type FontSet } from '../fonts';
import { byteLength, writeOut } from '../io';
import { Reporter, style } from '../log';
import { canvasOf, diagramDigest, diagramPdf, diagramPicture, diagramSvg, type DiagramFileFormat, type DrawSettings } from '../diagram/draw';
import { diagramEntry, diagramWarning, ERROR_PROBLEMS, type DiagramEntry } from '../diagram/report';
import { diagramTargets, type DiagramTarget } from '../diagram/targets';

const FORMATS: readonly DiagramFileFormat[] = ['svg', 'pdf', 'png', 'webp', 'jpeg'];
const EXT: Record<string, DiagramFileFormat> = { '.svg': 'svg', '.pdf': 'pdf', '.png': 'png', '.webp': 'webp', '.jpg': 'jpeg', '.jpeg': 'jpeg' };
const PROBLEMS: readonly DiagramProblem[] = ['syntaxError', 'typeUnsupported', 'styleIgnored', 'unknownClass', 'unknownTheme', 'chartDataMissing', 'scaled', 'hairline', 'textTooSmall', 'staleHint'];
const LENGTH_UNITS = new Set<DimensionUnit>(['mm', 'cm', 'in', 'pt', 'px']);

/** A length option: `8cm`, `120mm`, `480px`, `6pt`. */
function lengthOf(raw: string, name: string): Dimension {
  const m = /^(\d+(?:\.\d+)?)\s*([a-z]+)$/i.exec(raw.trim());
  const unit = m?.[2]?.toLowerCase() as DimensionUnit | undefined;
  if (!m || !unit || !LENGTH_UNITS.has(unit)) throw new UsageError(`--${name}: "${raw}" is not a length (mm, cm, in, pt or px)`);
  return { value: Number(m[1]), unit };
}

/** --width: `column`, `page`, a share (`60%`) or a length. */
function widthOf(raw: string | undefined): DiagramWidthContext | undefined {
  if (raw === undefined) return undefined;
  if (raw === 'column' || raw === 'page') return raw;
  const pct = /^(\d+(?:\.\d+)?)\s*%$/.exec(raw.trim());
  if (pct) {
    const v = Number(pct[1]) / 100;
    if (!(v > 0 && v <= 1)) throw new UsageError(`--width: a share runs from 1% to 100% (got "${raw}")`);
    return v >= 1 ? 'column' : v;
  }
  return lengthOf(raw, 'width');
}

/** The config warnings of the diagram settings (#2427): `diagrams`,
 *  `diagramThemes`, and a top-level key that means them (`diagram`). */
function diagramConfigWarnings(config: PostextConfig | undefined): ConfigWarning[] {
  return collectConfigWarnings(config).filter((w) => (w.kind === 'unknownConfigKey' || w.kind === 'configTypeMismatch')
    && (/^(?:htmlViewer\.overrides\.)?diagram(?:s|Themes)\b/.test(w.path) || w.suggestion === 'diagrams'));
}

/** --fail-on: the problems that fail the run. */
function failOnOf(opts: Options): Set<DiagramProblem> | undefined {
  const raw = opts.string('fail-on');
  if (raw === undefined) return undefined;
  const out = new Set<DiagramProblem>();
  for (const p of raw.split(',').map((s) => s.trim()).filter(Boolean)) {
    if (!(PROBLEMS as readonly string[]).includes(p)) throw new UsageError(`--fail-on: "${p}" is no diagram problem (${PROBLEMS.join(', ')})`);
    out.add(p as DiagramProblem);
  }
  return out;
}

/** The file name of a diagram in a folder: --pattern with {id}, {n},
 *  {chapter} and {format}/{ext}; ids made safe for a file name. */
function fileName(pattern: string, target: DiagramTarget, n: number, format: DiagramFileFormat): string {
  const safe = (s: string) => s.replace(/[\\/:*?"<>|\s]+/g, '-').replace(/^-+|-+$/g, '') || 'diagram';
  const ext = format === 'jpeg' ? 'jpg' : format;
  const chapter = target.chapter ? safe(target.chapter.replace(/\.[^.]+$/, '')) : '';
  return pattern.replace(/\{id\}/g, safe(target.id)).replace(/\{n\}/g, String(n)).replace(/\{chapter\}/g, chapter).replace(/\{format\}|\{ext\}/g, ext);
}

interface Run {
  settings: DrawSettings;
  format: DiagramFileFormat;
  /** Where each diagram goes: a file, stdout, a folder, or nowhere. */
  out?: string;
  folder: boolean;
  checkOnly: boolean;
}

function runOf(opts: Options, count: number): Run {
  const out = opts.string('out');
  const asked = opts.choice('format', [...FORMATS, 'jpg'] as const);
  const fromName = out && out !== '-' ? EXT[extname(out).toLowerCase()] : undefined;
  const format: DiagramFileFormat = asked === 'jpg' ? 'jpeg' : asked ?? fromName ?? 'svg';
  const checkOnly = opts.flag('check-only') === true;
  const folder = !checkOnly && count > 1 || (out !== undefined && out !== '-' && !fromName && (out.endsWith('/') || opts.flag('all') === true));
  if (count > 1 && out === '-') throw new UsageError('-o - writes one diagram; give a folder for several');
  const quality = opts.number('quality') ?? 90;
  if (!(quality >= 1 && quality <= 100)) throw new UsageError('--quality runs from 1 to 100');
  const dpi = opts.number('dpi') ?? 150;
  if (!(dpi > 0)) throw new UsageError('--dpi must be above 0');
  return {
    format,
    ...(out !== undefined ? { out } : {}),
    folder,
    checkOnly,
    settings: { padPx: 0, background: 'transparent', svgFonts: opts.choice('svg-fonts', ['embed', 'none'] as const) !== 'none', dpi, quality },
  };
}

/** Draw every target once: the check of each, written where asked. */
async function drawAll(ctx: CommandContext, reporter: Reporter, fonts?: FontSet): Promise<{ entries: DiagramEntry[]; failed: boolean; fonts: FontSet }> {
  const { opts } = ctx;
  const { book, targets } = await reporter.time('read', () => diagramTargets(ctx.inputs, opts, reporter));
  fonts ??= await reporter.time('fonts', () => resolveFonts(book, {
    fontDirs: opts.list('font-dir'),
    offline: opts.flag('offline') === true,
    ...(opts.string('cache-dir') ? { cacheDir: opts.string('cache-dir')! } : {}),
  }, reporter));
  const run = runOf(opts, targets.length);
  const pad = opts.string('pad');
  const padLength = pad ? lengthOf(pad, 'pad') : undefined;
  const bg = opts.string('background') ?? 'transparent';
  const width = widthOf(opts.string('width'));
  const fit = opts.choice('fit', ['column', 'natural'] as const);
  const theme = opts.string('theme');
  const nudgeRaw = opts.list('nudge').join(' ');
  const nudge = nudgeRaw ? readNudgeAttr(nudgeRaw) : undefined;
  if (nudgeRaw && !nudge) throw new UsageError(`--nudge: "${nudgeRaw}" reads no hint (write ID:X,Y, in em of the node labels)`);
  const failOn = failOnOf(opts);
  const strict = opts.flag('strict') === true;
  // The diagram settings as written (#2427): a key the engine does not
  // read (`diagrams.fontFamily`), a list given as an object map.
  const configWarnings = diagramConfigWarnings(book.config);
  for (const w of configWarnings) reporter.warn({ kind: w.kind, severity: 'warning', message: formatWarning(w), at: 'config', data: { path: w.path, value: w.value, ...(w.suggestion ? { suggestion: w.suggestion } : {}) } });
  const pattern = opts.string('pattern') ?? '{id}.{ext}';
  const entries: DiagramEntry[] = [];
  let failed = strict && configWarnings.length > 0;
  const names = new Set<string>();
  for (const [i, target] of targets.entries()) {
    const t0 = performance.now();
    const d: StandaloneDiagram = renderDiagramFor(target.input, book.config, {
      ...(width !== undefined ? { width } : {}),
      ...(fit ? { fit } : {}),
      ...(theme ? { theme } : {}),
      ...(nudge ? { nudge } : {}),
    });
    reporter.timings.draw = Math.round(((reporter.timings.draw ?? 0) + performance.now() - t0) * 10) / 10;
    // The padding at the book's dpi, the ground its paper or a colour.
    const settings: DrawSettings = { ...run.settings, padPx: padLength ? dimensionToPx(padLength, d.dpi) : 0, background: bg === 'paper' ? d.paper : bg };
    const ink = d.ink;
    let output: string | undefined;
    if (!run.checkOnly && (run.out !== undefined || targets.length === 1)) {
      output = run.folder ? join(run.out ?? '.', fileName(pattern, target, i + 1, run.format)) : run.out ?? fileName(pattern, target, 1, run.format);
      if (names.has(output)) throw new UsageError(`Two diagrams would be written to ${output}: add {n} or {chapter} to --pattern`);
      names.add(output);
      const w0 = performance.now();
      const bytes = await (async () => run.format === 'svg'
        ? await diagramSvg(d, ink, settings, fonts)
        : run.format === 'pdf'
          ? await diagramPdf(d, target, book, settings, fonts!, opts, reporter)
          : await diagramPicture(d, ink, settings, run.format))();
      await writeOut(output, bytes);
      reporter.timings.write = Math.round(((reporter.timings.write ?? 0) + performance.now() - w0) * 10) / 10;
      reporter.output({ kind: run.format, path: output, bytes: byteLength(bytes) });
    } else if (!run.checkOnly && targets.length > 1) {
      throw new UsageError('Several diagrams: give -o a folder (with --pattern for the names) or --check-only');
    }
    const entry = diagramEntry(target, d, diagramDigest(d), output);
    entries.push(entry);
    for (const p of d.problems) reporter.warn(diagramWarning(target, d, p));
    const own = d.problems.map((p) => p.problem);
    if (d.failed || own.some((p) => ERROR_PROBLEMS.has(p) && d.failed) || (strict && own.length > 0) || (failOn && own.some((p) => failOn.has(p)))) failed = true;
    const size = canvasOf(d, settings);
    reporter.info(`${target.id}: ${d.failed ? style.red('not drawn') : `${Math.round(d.scale * 100)} % in its ${d.context === 'page' ? 'text block' : 'column'}, ${Math.round((size.width * 254) / d.dpi) / 10} × ${Math.round((size.height * 254) / d.dpi) / 10} mm`}${own.length ? style.yellow(` — ${own.join(', ')}`) : ''}${output ? style.dim(` → ${output}`) : ''}`);
  }
  // Everything the inputs read, for --watch.
  watchPaths = book.watchPaths;
  return { entries, failed, fonts };
}

let watchPaths: string[] = [];

export default async function diagram(ctx: CommandContext): Promise<void> {
  const { opts, reporter } = ctx;
  const { entries, failed, fonts } = await drawAll(ctx, reporter);
  reporter.data.diagrams = entries;
  if (failed) reporter.exitCode = 3;
  if (!opts.flag('watch')) return;
  if (ctx.inputs.includes('-')) throw new UsageError('--watch reads files, not stdin');
  // Draw again on every change, one JSON line per round with --json.
  const json = reporter.json;
  const outs = [opts.string('out')].filter((p): p is string => !!p && p !== '-').map((p) => resolve(p));
  let timer: ReturnType<typeof setTimeout> | undefined;
  let running = false;
  const redraw = async () => {
    if (running) return;
    running = true;
    const round = new Reporter(json ? 'quiet' : reporter.level, json);
    const started = performance.now();
    try {
      const again = await drawAll(ctx, round, fonts);
      if (json) process.stdout.write(`${JSON.stringify({ ok: !again.failed, command: 'diagram', diagrams: again.entries, outputs: round.outputs, warnings: round.warnings, timings: { total: Math.round(performance.now() - started) }, exitCode: again.failed ? 3 : 0 })}\n`);
      else round.info(style.dim(`drawn in ${Math.round(performance.now() - started)} ms — watching`));
    } catch (err) {
      process.stderr.write(`${style.red('error')} ${(err as Error).message}\n`);
    } finally {
      running = false;
    }
  };
  if (json) {
    // The first round as a line too: the report at exit closes the stream.
    process.stdout.write(`${JSON.stringify({ ok: !failed, command: 'diagram', diagrams: entries, outputs: reporter.outputs, warnings: reporter.warnings, exitCode: failed ? 3 : 0 })}\n`);
  }
  const watchers: FSWatcher[] = [...new Set(watchPaths)].map((p) => watch(p, { recursive: true }, (_event, file) => {
    if (file) {
      const changed = resolve(p, String(file));
      if (outs.some((o) => changed === o || changed.startsWith(o + sep))) return;
    }
    clearTimeout(timer);
    timer = setTimeout(() => void redraw(), 80);
  }));
  process.stderr.write(style.dim(`watching ${[...new Set(watchPaths)].join(', ')} — Ctrl+C to stop\n`));
  await new Promise<void>((done) => {
    process.once('SIGINT', () => {
      for (const w of watchers) w.close();
      done();
    });
  });
  // Every round already went out as a line.
  if (json) process.exit(reporter.exitCode);
}
