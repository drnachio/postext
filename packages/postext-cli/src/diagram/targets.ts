// What `postext diagram` draws (#2033): standalone diagram files, stdin,
// one fence of a Markdown file (`chapter.md#fig:id`), one diagram of a book
// (`--id`), or every one (`--all`), each with the book's settings it is
// drawn under.

import { readFileSync } from 'node:fs';
import { basename, extname } from 'node:path';
import { diagramFencesOf, standaloneInputOfResource, type DiagramFormat, type StandaloneDiagramInput } from 'postext';
import { CliError, UsageError, type Options } from '../args';
import { applyBookOptions, loadBook, type Book } from '../input';
import type { Reporter } from '../log';

/** The diagram languages by file extension. */
export const DIAGRAM_EXTENSIONS: Readonly<Record<string, DiagramFormat>> = {
  '.mmd': 'mermaid',
  '.mermaid': 'mermaid',
  '.dot': 'dot',
  '.gv': 'dot',
  '.d2': 'd2',
  '.puml': 'plantuml',
  '.plantuml': 'plantuml',
};

const LANGS: Readonly<Record<string, DiagramFormat>> = {
  mermaid: 'mermaid', mmd: 'mermaid', dot: 'dot', graphviz: 'dot', gv: 'dot', d2: 'd2', plantuml: 'plantuml', puml: 'plantuml',
};

/** One diagram to draw. */
export interface DiagramTarget {
  id: string;
  input: StandaloneDiagramInput;
  /** The file it is written in, and the line of its first source line. */
  file: string;
  line: number;
  /** The chapter it is in, for a block of a book. */
  chapter?: string;
  caption?: string;
}

export interface DiagramTargets {
  /** The book whose settings they are drawn under (an empty one for
   *  standalone files with no book). */
  book: Book;
  targets: DiagramTarget[];
}

/** The `--lang` asked for, read. */
function langOf(opts: Options): DiagramFormat | undefined {
  const raw = opts.string('lang');
  if (raw === undefined) return undefined;
  const lang = LANGS[raw.toLowerCase()];
  if (!lang) throw new UsageError(`--lang must be mermaid, dot, d2 or plantuml (got "${raw}")`);
  return lang;
}

/** An input is a diagram file (or stdin) rather than a book. */
export function isDiagramFile(input: string): boolean {
  return input === '-' || DIAGRAM_EXTENSIONS[extname(input).toLowerCase()] !== undefined;
}

/** Split `chapter.md#fig:id` into the file and the id asked for. */
function fragmentOf(input: string): { path: string; id?: string } {
  const at = input.indexOf('#');
  if (at <= 0 || isDiagramFile(input)) return { path: input };
  return { path: input.slice(0, at), id: input.slice(at + 1) };
}

/** A book with no chapters, for diagram files drawn in the defaults (or
 *  in --design, --config and --set). */
function emptyBook(opts: Options): Book {
  const locale = opts.string('locale') ?? 'en';
  return { kind: 'markdown', name: 'diagram', id: 'diagram', locale, chapters: [], config: { locale }, resources: [], fonts: [], files: new Map(), watchPaths: [] };
}

function readStdin(): string {
  try {
    return readFileSync(0, 'utf8');
  } catch (err) {
    throw new CliError(`Could not read stdin: ${(err as Error).message}`);
  }
}

/** Read the inputs and pick the diagrams they ask for. */
export async function diagramTargets(inputs: readonly string[], opts: Options, reporter: Reporter): Promise<DiagramTargets> {
  if (inputs.length === 0) throw new UsageError('Give a diagram: a .mmd, .dot, .d2 or .puml file, "-" for stdin, a Markdown file (chapter.md#fig:id) or a book with --id');
  const lang = langOf(opts);
  const files = inputs.filter(isDiagramFile);
  const books = inputs.filter((i) => !isDiagramFile(i)).map(fragmentOf);
  if (files.filter((f) => f === '-').length > 1) throw new UsageError('stdin ("-") can be read once');
  let book: Book;
  if (books.length > 0) {
    book = await loadBook(books.map((b) => b.path), opts, reporter);
  } else {
    book = emptyBook(opts);
    await applyBookOptions(book, opts, reporter, true);
  }
  const targets: DiagramTarget[] = [];
  for (const file of files) {
    const source = file === '-' ? readStdin() : readText(file);
    const format = lang ?? (file === '-' ? 'mermaid' : DIAGRAM_EXTENSIONS[extname(file).toLowerCase()]!);
    targets.push({ id: file === '-' ? 'stdin' : basename(file, extname(file)), input: { source, format }, file: file === '-' ? '<stdin>' : file, line: 1 });
    if (file !== '-') book.watchPaths.push(file);
  }
  if (books.length > 0) targets.push(...bookTargets(book, books, opts));
  if (targets.length === 0) throw new UsageError('No diagram to draw');
  return { book, targets };
}

function readText(path: string): string {
  try {
    return readFileSync(path, 'utf8');
  } catch (err) {
    throw new CliError(`Could not read ${path}: ${(err as Error).message}`);
  }
}

/** The diagrams of a book the options and fragments ask for. */
function bookTargets(book: Book, asked: ReadonlyArray<{ path: string; id?: string }>, opts: Options): DiagramTarget[] {
  // Every diagram of the book: its fences, chapter by chapter, then the
  // diagram resources no fence makes.
  const all: DiagramTarget[] = [];
  for (const chapter of book.chapters) {
    const file = chapter.file ?? chapter.title;
    for (const f of diagramFencesOf(chapter.markdown, book.config)) {
      const { id, sourceStart: _s, sourceEnd: _e, line, ...input } = f;
      all.push({ id, input, file, line, chapter: file, ...(input.caption ? { caption: input.caption } : {}) });
    }
  }
  const fenced = new Set(all.map((t) => t.id));
  for (const r of book.resources) {
    const input = standaloneInputOfResource(r);
    if (input && !fenced.has(r.id)) all.push({ id: r.id, input, file: `resource ${r.id}`, line: 1, ...(r.caption ? { caption: r.caption } : {}) });
  }
  const ids = [...opts.list('id'), ...asked.map((a) => a.id).filter((id): id is string => !!id)];
  const index = opts.number('index');
  if (opts.flag('all')) {
    if (all.length === 0) throw new UsageError(`${asked.map((a) => a.path).join(' ')} holds no diagram`);
    return all;
  }
  if (ids.length > 0) {
    return ids.map((id) => {
      const hit = all.find((t) => t.id === id) ?? all.find((t) => t.id === `fig:${id}`);
      if (!hit) throw new UsageError(`No diagram "${id}"${all.length ? ` (the diagrams: ${all.map((t) => t.id).slice(0, 12).join(', ')}${all.length > 12 ? '…' : ''})` : ''}`);
      return hit;
    });
  }
  if (index !== undefined) {
    if (!Number.isInteger(index) || index < 1 || index > all.length) throw new UsageError(`--index: ${all.length} diagram${all.length === 1 ? '' : 's'} to pick from (asked for ${index})`);
    return [all[index - 1]!];
  }
  if (all.length === 1) return all;
  throw new UsageError(all.length === 0
    ? `${asked.map((a) => a.path).join(' ')} holds no diagram`
    : `${all.length} diagrams: pick one with --id (${all.map((t) => t.id).slice(0, 12).join(', ')}${all.length > 12 ? '…' : ''}), --index N or --all`);
}
