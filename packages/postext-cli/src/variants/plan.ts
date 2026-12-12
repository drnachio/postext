// Which variants a run builds and where each one's files go (#1984):
// `--all-variants` or `--variants a,b`, and `book.pdf` → `book.teacher.pdf`
// (or `--out-pattern`, or a `{variant}` in the path).

import { basename, dirname, extname, join } from 'node:path';
import type { PostextConfig } from 'postext';
import { UsageError, type OptionValue, type Options } from '../args';

/** Whether the options ask for several variants. */
export function asksForVariants(opts: Options): boolean {
  return opts.flag('all-variants') === true || opts.has('variants');
}

/** The variants to build, in the order the book declares them (or the
 *  order --variants names them). */
export function chosenVariants(config: PostextConfig, opts: Options): string[] {
  const declared = Object.keys(config.conditions?.variants ?? {});
  const all = opts.flag('all-variants') === true;
  const listed = opts.string('variants');
  if (all && listed !== undefined) throw new UsageError('--all-variants and --variants: say one of them');
  if (opts.has('variant')) throw new UsageError('--variant builds one version; --all-variants and --variants build several: say one of them');
  if (declared.length === 0) throw new UsageError(`--${all ? 'all-variants' : 'variants'}: the book declares no variants (conditions.variants)`);
  if (all) return declared;
  const names = [...new Set((listed ?? '').split(',').map((n) => n.trim()).filter(Boolean))];
  if (names.length === 0) throw new UsageError('--variants takes a comma-separated list of variant names');
  const unknown = names.filter((n) => !declared.includes(n));
  if (unknown.length > 0) throw new UsageError(`--variants: the book declares no variant ${unknown.map((n) => `"${n}"`).join(', ')} (it has ${declared.join(', ')})`);
  return names;
}

const DEFAULT_PATTERN = '{name}.{variant}.{ext}';

/**
 * The path of `variant`'s file: a `{variant}` in `path` is replaced; else
 * the file name goes through the pattern, `{name}` and `{ext}` being the
 * name and the extension of `path` (`out/book.pdf` → `out/book.teacher.pdf`;
 * a folder, with no extension, → `site.teacher`).
 */
export function variantPath(path: string, variant: string, pattern = DEFAULT_PATTERN): string {
  if (path === '-') throw new UsageError('Several variants cannot all be written to standard output: give -o a file name');
  if (path.includes('{variant}')) return path.replaceAll('{variant}', variant);
  if (!pattern.includes('{variant}')) throw new UsageError(`--out-pattern needs {variant}, or every variant writes the same file (got "${pattern}")`);
  const trimmed = path.replace(/[/\\]+$/, '');
  const file = basename(trimmed);
  const ext = extname(file);
  const name = ext ? file.slice(0, -ext.length) : file;
  const named = pattern
    .replaceAll('{name}', name)
    .replaceAll('{variant}', variant)
    .replace(ext ? /\{ext\}/g : /[.]?\{ext\}/g, ext.slice(1));
  const dir = dirname(trimmed);
  return dir === '.' ? named : join(dir, named);
}

/**
 * The options one variant's run takes: the variant named (so a thread
 * that opens the book again opens this version of it), every output
 * moved to the variant's path, and the options of the whole run left out.
 * `outputs`: the options that name a file and the path each one takes
 * when not given (undefined: an output not asked for).
 */
export function variantOptions(
  values: Record<string, OptionValue>,
  variant: string,
  outputs: Record<string, string | undefined>,
): Record<string, OptionValue> {
  const pattern = typeof values['out-pattern'] === 'string' ? values['out-pattern'] : undefined;
  const own: Record<string, OptionValue> = {};
  for (const [key, value] of Object.entries(values)) {
    if (key === 'all-variants' || key === 'variants' || key === 'out-pattern') continue;
    own[key] = value;
  }
  own.variant = variant;
  for (const [key, path] of Object.entries(outputs)) if (path !== undefined) own[key] = variantPath(path, variant, pattern);
  return own;
}

/** Two variants written to one file: the pattern lost {variant}'s place. */
export function checkDistinct(paths: ReadonlyMap<string, readonly string[]>): void {
  const owner = new Map<string, string>();
  for (const [variant, list] of paths) {
    for (const p of list) {
      const other = owner.get(p);
      if (other !== undefined) throw new UsageError(`The variants ${other} and ${variant} would both write ${p}`);
      owner.set(p, variant);
    }
  }
}
