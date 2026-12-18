// `postext jats` and `postext build --jats` (#1964) on the fixture article
// of postext/jats: the XML and its figures, the packages, the PDF beside
// it and the Crossref deposit. The XML is validated with xmllint against
// the JATS DTD when both are at hand (postext's tests fetch the DTD into
// its node_modules/.cache; CI's `jats` job validates on its own).
import { describe, expect, it } from 'bun:test';
import { existsSync, mkdtempSync, readFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';

const MAIN = resolve(import.meta.dir, '..', 'main.ts');
const cmd = process.env.POSTEXT_BIN ? [resolve(process.env.POSTEXT_BIN)] : [process.execPath, MAIN];
const POSTEXT = resolve(import.meta.dir, '..', '..', '..', 'postext');
const FIXTURE = join(POSTEXT, 'src', 'jats', '__fixtures__');
const DTD = join(POSTEXT, 'node_modules', '.cache', 'jats-dtd', 'JATS-Publishing-1-4-MathML3-DTD', 'JATS-journalpublishing1-4-mathml3.dtd');

function run(args: string[], cwd: string) {
  const r = Bun.spawnSync([...cmd, ...args], { cwd, env: { ...process.env, NO_COLOR: '1', POSTEXT_CACHE_DIR: join(cwd, '.cache') } });
  return { code: r.exitCode, stdout: r.stdout.toString(), stderr: r.stderr.toString() };
}

const ARTICLE = [join(FIXTURE, 'article.md'), '--resources', join(FIXTURE, 'resources'), '--offline'];

async function unzip(path: string): Promise<Record<string, Uint8Array>> {
  const { unzipSync } = await import(Bun.resolveSync('fflate', resolve(POSTEXT, '..', 'postext-epub'))) as { unzipSync: (b: Uint8Array) => Record<string, Uint8Array> };
  return unzipSync(new Uint8Array(readFileSync(path)));
}

/** xmllint's errors for the file, or undefined when it cannot run. */
function dtdErrors(file: string): string[] | undefined {
  if (!existsSync(DTD) || Bun.spawnSync(['xmllint', '--version']).exitCode !== 0) return undefined;
  const r = Bun.spawnSync(['xmllint', '--noout', '--nonet', '--dtdvalid', DTD, file]);
  return r.stderr.toString().split('\n').filter((l) => /error/i.test(l));
}

describe('postext jats', () => {
  it('writes the article and its figure beside it', () => {
    const dir = mkdtempSync(join(tmpdir(), 'postext-jats-'));
    const r = run(['jats', ...ARTICLE, '-o', 'out/article.xml', '--json'], dir);
    expect(r.code).toBe(0);
    const report = JSON.parse(r.stdout) as { outputs: { kind: string }[]; warnings: unknown[] };
    expect(report.outputs.map((o) => o.kind)).toEqual(['jats']);
    expect(report.warnings).toEqual([]);
    const xml = readFileSync(join(dir, 'out/article.xml'), 'utf8');
    expect(xml).toContain('<!DOCTYPE article PUBLIC "-//NLM//DTD JATS (Z39.96) Journal Publishing DTD with MathML3 v1.4 20241031//EN"');
    // The book's citation style prints the mixed citations.
    expect(xml).toContain('<mixed-citation publication-type="book">Viruega, J. R., &amp; Moral, J. (2011).');
    expect(existsSync(join(dir, 'out/fig-sensors.svg'))).toBe(true);
    const errors = dtdErrors(join(dir, 'out/article.xml'));
    if (errors) expect(errors).toEqual([]);
  }, 60_000);

  it('packs the article for PubMed Central with its PDF, and writes the Crossref deposit', async () => {
    const dir = mkdtempSync(join(tmpdir(), 'postext-jats-'));
    const r = run(['jats', ...ARTICLE, '--profile', 'pmc', '--package', 'pmc', '--with-pdf', '-o', 'jmfe.zip',
      '--crossref', 'deposit.xml', '--depositor-name', 'Field Press', '--depositor-email', 'doi@example.org', '--registrant', 'Field Press', '--json'], dir);
    expect(r.code).toBe(0);
    const files = await unzip(join(dir, 'jmfe.zip'));
    expect(Object.keys(files).sort()).toEqual(['fig-sensors.png', 'jmfe.pdf', 'jmfe.xml']);
    expect(new TextDecoder().decode(files['jmfe.pdf']!.subarray(0, 5))).toBe('%PDF-');
    expect([...files['fig-sensors.png']!.subarray(1, 4)]).toEqual([0x50, 0x4e, 0x47]);
    const deposit = readFileSync(join(dir, 'deposit.xml'), 'utf8');
    expect(deposit).toContain('<doi>10.5555/jmfe.2026.0181</doi><resource>https://doi.org/10.5555/jmfe.2026.0181</resource>');
    expect(deposit).toContain('<citation key="ref2">');
  }, 60_000);

  it('asks for the depositor with --crossref', () => {
    const dir = mkdtempSync(join(tmpdir(), 'postext-jats-'));
    const r = run(['jats', ...ARTICLE, '-o', 'a.xml', '--crossref', 'd.xml'], dir);
    expect(r.code).toBe(2);
    expect(r.stderr).toContain('--crossref needs --depositor-name');
  }, 60_000);

  it('writes a MECA package from `postext build`', async () => {
    const dir = mkdtempSync(join(tmpdir(), 'postext-jats-'));
    const r = run(['build', ...ARTICLE, '--jats', 'article.zip', '--jats-package', 'meca', '--jats-tag-set', 'archiving', '--json'], dir);
    expect(r.code).toBe(0);
    const files = await unzip(join(dir, 'article.zip'));
    expect(Object.keys(files).sort()).toEqual(['content/article.xml', 'content/fig-sensors.svg', 'manifest.xml']);
    expect(new TextDecoder().decode(files['content/article.xml']!)).toContain('Journal Archiving and Interchange DTD with MathML3 v1.4');
  }, 60_000);
});
