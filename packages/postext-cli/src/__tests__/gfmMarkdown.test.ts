// GitHub-flavoured Markdown on the command line (#1950): loose Markdown
// takes the pictures its images name by path, relative to the chapter,
// and `--markdown gfm|none` sets `markdown.compat` over the book's.
import { describe, expect, it } from 'bun:test';
import { mkdirSync, mkdtempSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { Options, UsageError } from '../args';
import { BOOK_OPTIONS } from '../commands';
import { loadBook, looseBundleInput } from '../input';
import type { Reporter } from '../log';

const SVG = '<svg xmlns="http://www.w3.org/2000/svg" width="40" height="20" viewBox="0 0 40 20"><rect width="40" height="20" fill="#c33"/></svg>';
const reporter = { warn: () => {}, detail: () => {}, data: {} } as unknown as Reporter;

function folder(): string {
  const dir = mkdtempSync(join(tmpdir(), 'postext-gfm-'));
  mkdirSync(join(dir, 'docs', 'img'), { recursive: true });
  mkdirSync(join(dir, 'shared'));
  writeFileSync(join(dir, 'docs', 'img', 'bar.svg'), SVG);
  writeFileSync(join(dir, 'shared', 'map.svg'), SVG);
  writeFileSync(join(dir, 'docs', 'readme.md'), [
    '# Readme',
    '',
    '![A red bar](img/bar.svg "The bar")',
    '',
    '![The map][map]',
    '',
    '![Remote](https://example.com/x.png)',
    '',
    '![Missing](img/none.svg)',
    '',
    '[map]: ../shared/map.svg',
    '',
  ].join('\n'));
  return dir;
}

describe('loose Markdown and the pictures it names', () => {
  it('makes a resource of each local picture an image names, keeping its path', async () => {
    const dir = folder();
    const input = await looseBundleInput([join(dir, 'docs', 'readme.md')], new Options({}));
    const ids = input.resources!.map((r) => r.id).sort();
    expect(ids).toEqual(['bar', 'map']);
    const bar = input.resources!.find((r) => r.id === 'bar')!;
    expect(bar.kind).toBe('svg');
    expect(bar.svg?.fileId).toBe('resources/img/bar.svg');
    expect(input.resources!.find((r) => r.id === 'map')!.svg?.fileId).toBe('resources/shared/map.svg');
    const files = input.files!;
    expect((files instanceof Map ? [...files.keys()] : Object.keys(files)).sort()).toEqual(['resources/img/bar.svg', 'resources/shared/map.svg']);
  });

  it('leaves a picture a --resources folder already gives', async () => {
    const dir = folder();
    const input = await looseBundleInput([join(dir, 'docs', 'readme.md')], new Options({ resources: join(dir, 'docs', 'img') }));
    expect(input.resources!.map((r) => r.id).sort()).toEqual(['bar', 'map']);
    expect(input.resources!.filter((r) => r.id === 'bar')).toHaveLength(1);
  });
});

describe('--markdown', () => {
  it('is listed among the book options', () => {
    expect(BOOK_OPTIONS.find((o) => o.name === 'markdown')?.arg).toBe('gfm|none');
  });

  it('sets markdown.compat, and refuses another value', async () => {
    const dir = folder();
    const md = join(dir, 'docs', 'readme.md');
    expect((await loadBook([md], new Options({}), reporter)).config.markdown).toBeUndefined();
    expect((await loadBook([md], new Options({ markdown: 'none' }), reporter)).config.markdown).toEqual({ compat: 'none' });
    expect((await loadBook([md], new Options({ markdown: 'gfm' }), reporter)).config.markdown).toEqual({ compat: 'gfm' });
    await expect(loadBook([md], new Options({ markdown: 'commonmark' }), reporter)).rejects.toBeInstanceOf(UsageError);
  });
});
