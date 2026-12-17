// `postext bits` and `postext build --bits` (#2005) on the fixture book of
// postext/jats: the XML and its figure, the zip, the version asked for.
// The XML is validated with xmllint against the BITS DTD when both are at
// hand (postext's tests fetch the DTD into its node_modules/.cache; CI's
// `jats` job validates on its own).
import { describe, expect, it } from 'bun:test';
import { existsSync, mkdtempSync, readFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';

const MAIN = resolve(import.meta.dir, '..', 'main.ts');
const cmd = process.env.POSTEXT_BIN ? [resolve(process.env.POSTEXT_BIN)] : [process.execPath, MAIN];
const POSTEXT = resolve(import.meta.dir, '..', '..', '..', 'postext');
const FIXTURE = join(POSTEXT, 'src', 'jats', '__fixtures__');
const DTD = join(POSTEXT, 'node_modules', '.cache', 'bits-dtd', 'BITS-2-2-DTD', 'BITS-book2-2.dtd');

function run(args: string[], cwd: string) {
  const r = Bun.spawnSync([...cmd, ...args], { cwd, env: { ...process.env, NO_COLOR: '1', POSTEXT_CACHE_DIR: join(cwd, '.cache') } });
  return { code: r.exitCode, stdout: r.stdout.toString(), stderr: r.stderr.toString() };
}

const BOOK = [join(FIXTURE, 'book'), '--config', join(FIXTURE, 'book', 'config.json'), '--resources', join(FIXTURE, 'resources'), '--offline'];

/** xmllint's errors for the file, or undefined when it cannot run. */
function dtdErrors(file: string): string[] | undefined {
  if (!existsSync(DTD) || Bun.spawnSync(['xmllint', '--version']).exitCode !== 0) return undefined;
  const r = Bun.spawnSync(['xmllint', '--noout', '--nonet', '--dtdvalid', DTD, file]);
  return r.stderr.toString().split('\n').filter((l) => /error/i.test(l));
}

describe('postext bits', () => {
  it('writes the book and its figure beside it', () => {
    const dir = mkdtempSync(join(tmpdir(), 'postext-bits-'));
    const r = run(['bits', ...BOOK, '-o', 'out/book.xml', '--json'], dir);
    expect(r.code).toBe(0);
    const report = JSON.parse(r.stdout) as { outputs: { kind: string }[]; warnings: unknown[] };
    expect(report.outputs.map((o) => o.kind)).toEqual(['bits']);
    expect(report.warnings).toEqual([]);
    const xml = readFileSync(join(dir, 'out/book.xml'), 'utf8');
    expect(xml).toContain('<!DOCTYPE book PUBLIC "-//NLM//DTD BITS Book Interchange DTD v2.2 20250930//EN"');
    expect(xml).toContain('<book-part id="part-I" book-part-type="part">');
    expect(xml).toContain('<isbn>978-0-306-40615-7</isbn>');
    // The book's citation style prints the mixed citations.
    expect(xml).toContain('<mixed-citation publication-type="book">Viruega, J. R., &amp; Moral, J. (2011).');
    expect(existsSync(join(dir, 'out/fig-sensors.svg'))).toBe(true);
    const errors = dtdErrors(join(dir, 'out/book.xml'));
    if (errors) expect(errors).toEqual([]);
  }, 60_000);

  it('packs the book in a zip from `postext build`, in the version asked for', async () => {
    const dir = mkdtempSync(join(tmpdir(), 'postext-bits-'));
    const r = run(['build', ...BOOK, '--bits', 'book.zip', '--bits-package', 'zip', '--bits-version', '2.1', '--json'], dir);
    expect(r.code).toBe(0);
    const { unzipSync } = await import(Bun.resolveSync('fflate', resolve(POSTEXT, '..', 'postext-epub'))) as { unzipSync: (b: Uint8Array) => Record<string, Uint8Array> };
    const files = unzipSync(new Uint8Array(readFileSync(join(dir, 'book.zip'))));
    expect(Object.keys(files).sort()).toEqual(['book.xml', 'fig-sensors.svg']);
    expect(new TextDecoder().decode(files['book.xml']!)).toContain('BITS Book Interchange DTD v2.1');
  }, 60_000);
});
