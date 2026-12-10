import { existsSync, readFileSync, statSync } from 'node:fs';
import { basename, join } from 'node:path';
import { inspectBundleJoin, isMarkdownFileName, joinBundleFiles, openBundleZip, zipBundle, type BundleJoinInspection, type BundleJoinPart, type PartChoice, type PartProblem } from 'postext/bundle';
import { CliError, UsageError } from '../args';
import type { CommandContext } from '../context';
import { isProjectOnlyFile, readTree } from '../input';
import { byteLength, writeAtomic, writeOut } from '../io';
import { style } from '../log';

/** A book's files: a folder with preset.json (its project-only files left
 *  out) or a .postext. */
function readBook(path: string, what: string): { files: Map<string, Uint8Array>; kind: 'folder' | 'bundle'; rootPrefix: string } {
  if (!existsSync(path)) throw new CliError(`No such file or folder: ${path}`);
  if (statSync(path).isDirectory()) {
    const files = new Map([...readTree(path)].filter(([rel]) => !isProjectOnlyFile(rel)));
    if (!files.has('preset.json')) throw new CliError(`${path} has no preset.json: give a book folder or a .postext as the ${what}`);
    return { files, kind: 'folder', rootPrefix: '' };
  }
  try {
    const zip = openBundleZip(new Uint8Array(readFileSync(path)));
    return { files: new Map(zip.files), kind: 'bundle', rootPrefix: zip.rootPrefix };
  } catch (err) {
    throw new CliError(`${path}: ${(err as Error).message}`);
  }
}

/** A part to join: a `.postext`, a book folder or a Markdown chapter. */
function readPart(path: string): BundleJoinPart {
  const name = basename(path);
  if (isMarkdownFileName(path) && existsSync(path) && !statSync(path).isDirectory()) return { name, markdown: new Uint8Array(readFileSync(path)) };
  return { name, files: readBook(path, 'part').files };
}

const CHOICES = 'add, add:N, replace, replace:N, add@K, replace@K or skip';

/** `--chapters "replace,add:5,add@0,skip"`: one entry per chapter of the
 *  part, in its order. A number after `:` moves a numbered chapter there;
 *  `@K` places a chapter with no number by position: after the book's
 *  chapter K (counted from 1; `add@0` first), or in place of it. Left
 *  without either, a chapter with no number goes where `proposed` says. */
export function parseJoinChapters(spec: string, own: readonly (number | null)[], proposed: readonly PartChoice[] = []): PartChoice[] {
  const entries = spec.split(',').map((s) => s.trim());
  if (entries.length !== own.length) throw new UsageError(`--chapters needs one entry per chapter of the part (it has ${own.length}): ${CHOICES}`);
  return entries.map((entry, i) => {
    const m = /^(add|replace|skip)(?::(\d+)|@(\d+))?$/.exec(entry);
    if (!m) throw new UsageError(`--chapters: "${entry}" is not ${CHOICES}`);
    const action = m[1] as PartChoice['action'];
    if (m[3] !== undefined) {
      if (own[i] !== null) throw new UsageError(`--chapters: "${entry}": chapter ${i + 1} of the part has a number; place it with ${action}:N`);
      return { action, number: proposed[i]?.number ?? 1, at: Number(m[3]) - 1 };
    }
    if (m[2] === undefined && own[i] === null && proposed[i]?.at !== undefined) return { action, number: proposed[i]!.number, at: proposed[i]!.at! };
    const number = m[2] !== undefined ? Number(m[2]) : own[i] ?? 0;
    return { action, number };
  });
}

/** `--rename fig-1-1=fig-9-1` (repeatable). */
export function parseJoinRenames(list: readonly string[]): Record<string, string> {
  const out: Record<string, string> = {};
  for (const item of list) {
    const at = item.indexOf('=');
    if (at <= 0 || at === item.length - 1) throw new UsageError(`--rename: "${item}" is not OLD=NEW`);
    out[item.slice(0, at).trim()] = item.slice(at + 1).trim();
  }
  return out;
}

const PROBLEMS: Record<PartProblem, string> = {
  noSuchChapter: 'the book has no chapter with that number to replace',
  sameNumber: 'the number is taken (by the book or another chapter of the part): replace that chapter, or choose another number',
  badNumber: 'the number must be 1 or more',
  unnumbered: 'it has no numbered heading, so the chapters after the one it replaces would lose a number: add it instead',
  samePlace: 'another chapter of the part takes the place of that chapter',
};

function printPlan(seen: BundleJoinInspection, info: (line: string) => void): void {
  info(style.bold('Book') + style.dim(` (${seen.locale})`));
  for (const c of seen.book) info(`  ${c.number === null ? style.dim(' –') : String(c.number).padStart(2)}  ${c.title}  ${style.dim(c.file)}`);
  info(style.bold('Part'));
  const several = new Set(seen.sources ?? []).size > 1;
  seen.part.forEach((c, i) => {
    const choice = seen.choices[i]!;
    const at = seen.replaces[i]!;
    const placed = c.number === null && choice.at !== undefined;
    const what = choice.action === 'skip' ? style.dim('left out')
      : choice.action === 'replace' ? `replaces ${at >= 0 && at < seen.book.length ? `"${seen.book[at]!.title}"` : `chapter ${choice.number}`}`
        : !placed ? `added as chapter ${choice.number}`
          : choice.at! < 0 ? 'added first' : `added after "${seen.book[choice.at!]?.title ?? choice.at! + 1}"`;
    info(`  ${c.number === null ? style.dim(' –') : String(c.number).padStart(2)}  ${c.title}: ${what}${several ? style.dim(`  ${seen.sources![i]}`) : ''}`);
  });
  for (const c of seen.clashes) info(`  ${style.yellow('rename')} ${c.id} → ${c.rename} ${style.dim('(the book keeps using its own)')}`);
}

/** `postext join <book> <part>…`: the chapters of other books (a part of
 *  this one made apart) and Markdown chapters joined to it, each at its
 *  number or, with none, in its place (#1727, #1923). */
export default async function joinCommand(ctx: CommandContext): Promise<void> {
  const { opts, reporter, inputs } = ctx;
  if (inputs.length < 2) throw new UsageError('Give the book (folder or .postext) and the files whose chapters join it (.postext books, book folders, Markdown chapters)');
  const [bookPath, ...partPaths] = inputs as [string, ...string[]];
  const book = readBook(bookPath, 'book');
  const part = partPaths.map(readPart);
  const locale = opts.string('locale');
  const renames = parseJoinRenames(opts.list('rename'));
  const proposed = await inspectBundleJoin(book.files, part, { ...(locale ? { locale } : {}), placeUnnumbered: true });
  const spec = opts.string('chapters');
  const choices = spec ? parseJoinChapters(spec, proposed.part.map((c) => c.number), proposed.choices) : proposed.choices;
  const seen = await inspectBundleJoin(book.files, part, { ...(locale ? { locale } : {}), choices, renames });
  if (proposed.sources) seen.sources = proposed.sources;
  seen.clashes = seen.clashes.map((c) => ({ id: c.id, rename: renames[c.id] ?? c.rename }));
  reporter.data.join = seen;
  printPlan(seen, (line) => reporter.info(line));

  if (seen.problems.length > 0) {
    throw new CliError(`The choices do not fit the book:\n${seen.problems.map((p) => `  chapter ${p.chapter + 1} of the part ("${seen.part[p.chapter]!.title}"): ${PROBLEMS[p.problem]}`).join('\n')}\nChoose with --chapters, e.g. --chapters "${seen.part.map(() => 'add').join(',')}"`);
  }
  if (seen.badNames.length > 0) throw new CliError(`These resources cannot take the names given (an id of letters, digits, _ . : -, free in the book and the part): ${seen.badNames.join(', ')}`);
  if (seen.choices.every((c) => c.action === 'skip')) throw new CliError('No chapter of the part is chosen to join the book');
  if (opts.flag('dry-run')) {
    reporter.info('dry run: nothing was written');
    return;
  }

  const joined = await joinBundleFiles(book.files, part, { ...(locale ? { locale } : {}), choices, renames });
  reporter.data.added = joined.added;
  reporter.data.replaced = joined.replaced;
  reporter.data.resources = joined.resources;
  reporter.data.renamed = joined.renamed;
  reporter.data.fontsAdded = joined.fontsAdded;
  reporter.data.written = joined.written;
  const out = opts.string('out');
  if (out && /\.postext$/i.test(out) || (!out && book.kind === 'bundle')) {
    const target = out ?? bookPath;
    const prefix = out ? '' : book.rootPrefix;
    const bytes = zipBundle(Object.fromEntries([...joined.files].map(([p, b]) => [prefix + p, b])), { mtime: new Date(1980, 0, 1) });
    if (out) await writeOut(target, bytes);
    else writeAtomic(target, bytes);
    reporter.output({ kind: 'postext', path: target, bytes: byteLength(bytes) });
  } else if (out) {
    for (const [path, bytes] of joined.files) await writeOut(join(out, path), bytes);
    reporter.output({ kind: 'folder', path: out });
  } else {
    // The book folder itself: only the files the join wrote.
    for (const path of joined.written) writeAtomic(join(bookPath, path), joined.files.get(path)!);
    reporter.output({ kind: 'folder', path: bookPath });
  }
  const say = (n: number, what: string) => `${n} ${what}${n === 1 ? '' : 's'}`;
  reporter.info(`${say(joined.added.length, 'chapter')} added, ${joined.replaced.length} replaced, ${say(joined.resources.length, 'resource')}${joined.renamed.length ? ` (${joined.renamed.map((r) => `${r.from} → ${r.to}`).join(', ')})` : ''}${joined.fontsAdded.length ? `, fonts added: ${joined.fontsAdded.join(', ')}` : ''}`);
}
