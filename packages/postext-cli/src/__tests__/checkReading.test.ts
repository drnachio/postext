// #2414: `postext check` reports cross-references whose words name another
// target and the reflowable EPUB's reading order, with file and line;
// `postext epub` keeps the identifier a book declares when its title
// changes. The CLI run from its sources (or POSTEXT_BIN), as cli.test.ts.
import { describe, expect, it } from 'bun:test';
import { mkdirSync, mkdtempSync, readFileSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';

const MAIN = resolve(import.meta.dir, '..', 'main.ts');
const cmd = process.env.POSTEXT_BIN ? [resolve(process.env.POSTEXT_BIN)] : [process.execPath, MAIN];
const EPUB = resolve(import.meta.dir, '..', '..', '..', 'postext-epub');

function run(args: string[], cwd: string) {
  const r = Bun.spawnSync([...cmd, ...args], { cwd, env: { ...process.env, NO_COLOR: '1', POSTEXT_CACHE_DIR: join(cwd, '.cache') } });
  return { code: r.exitCode, stdout: r.stdout.toString(), stderr: r.stderr.toString() };
}

// 1×1 PNG.
const PNG = Buffer.from('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8DwHwAFBQIAX8jx0gAAAABJRU5ErkJggg==', 'base64');

type Report = { warnings: { kind: string; message: string; at?: string; data?: Record<string, unknown> }[]; crossRefs?: unknown; readingOrder?: unknown };

/** The `dc:identifier` of an EPUB file. */
async function identifierOf(path: string): Promise<string> {
  const { unzipSync, strFromU8 } = await import(Bun.resolveSync('fflate', EPUB)) as {
    unzipSync: (b: Uint8Array) => Record<string, Uint8Array>;
    strFromU8: (b: Uint8Array) => string;
  };
  const files = unzipSync(new Uint8Array(readFileSync(path)));
  const opf = Object.keys(files).find((p) => p.endsWith('.opf'))!;
  return /<dc:identifier[^>]*>([^<]*)<\/dc:identifier>/.exec(strFromU8(files[opf]!))![1]!;
}

describe('postext check (#2414)', () => {
  it('reports cross-reference words and the reading order with file and line, in --json', () => {
    const dir = mkdtempSync(join(tmpdir(), 'postext-cli-2414-'));
    mkdirSync(join(dir, 'ch'));
    mkdirSync(join(dir, 'res'));
    writeFileSync(join(dir, 'res', 'map.png'), PNG);
    writeFileSync(join(dir, 'res', 'plan.png'), PNG);
    writeFileSync(join(dir, 'ch', '01.md'), [
      '---', 'title: Rivers', '---', '', // 1–4
      '# One', // 5
      '',
      'See :ref{id="map"} and :ref{id="plan"}.', // 7
      '',
      'As [Figure 1.1](#map) shows, [Figure 1.1](#plan) does not.', // 9
      '',
      'The measurements we took show that', // 11
      '',
      ':::callout{title="Note"}', // 13
      'On the instruments.',
      ':::',
      '',
      'the river rose every year.', // 17
      '',
      '### Too deep', // 19
      '',
      'Text.',
    ].join('\n'));
    writeFileSync(join(dir, 'ch', '02.md'), '# Two\n\nBack to [Table 1.1](#map).\n');
    const r = run(['check', 'ch', '--resources', 'res', '--offline', '--json'], dir);
    const report = JSON.parse(r.stdout) as Report;
    const mine = report.warnings.filter((w) => w.kind.startsWith('crossRef.') || w.kind.startsWith('readingOrder.'));
    expect(mine.map((w) => [w.kind, w.at])).toEqual([
      ['crossRef.numberMismatch', 'ch/01.md:9'],
      ['crossRef.typeMismatch', 'ch/02.md:3'],
      ['readingOrder.headingSkip', 'ch/01.md:19'],
      ['readingOrder.interruptedParagraph', 'ch/01.md:13'],
    ]);
    expect(mine[0]!.data).toEqual({ id: 'plan', written: 'Figure 1.1', expected: 'Figure 1.2' });
    expect(mine[0]!.message).toContain('which the book numbers Figure 1.2');
    expect(mine[2]!.data).toMatchObject({ from: 1, to: 3, text: 'Too deep' });
    expect(mine[3]!.data).toMatchObject({ interruption: 'box', after: 'the river rose every year.' });
    expect(report).toMatchObject({ crossRefs: { issues: 2 }, readingOrder: { issues: 2 } });
    // Warnings fail the check under --strict only.
    expect(r.code).toBe(0);
    expect(run(['check', 'ch', '--resources', 'res', '--offline', '--strict', '-q'], dir).code).toBe(3);
  }, 60_000);
});

describe('postext epub keeps the declared identifier (#2414)', () => {
  it('when the title changes, from preset.json, the front matter or --identifier', async () => {
    const dir = mkdtempSync(join(tmpdir(), 'postext-cli-2414-'));
    const project = join(dir, 'book');
    mkdirSync(join(project, 'chapters'), { recursive: true });
    const write = (title: string, frontId = '') => {
      writeFileSync(join(project, 'chapters', '01.md'), `---\ntitle: ${title}\nauthor: Ada\n${frontId}---\n\n# One\n\nText.\n`);
      writeFileSync(join(project, 'chapters', '02.md'), '# Two\n\nMore text.\n');
      writeFileSync(join(project, 'preset.json'), JSON.stringify({
        version: 2, id: 'rivers', name: title, identifier: 'urn:uuid:6a1f2c9e-3b4d-5e6f-8a7b-9c0d1e2f3a4b',
        chapters: [{ title: 'One', file: 'chapters/01.md' }, { title: 'Two', file: 'chapters/02.md' }],
      }));
    };
    const epub = async (name: string, ...extra: string[]) => {
      expect(run(['epub', 'book', '--layout', 'reflowable', '-o', name, '--offline', '-q', ...extra], dir).code).toBe(0);
      return identifierOf(join(dir, name));
    };
    write('Working title');
    expect(await epub('a.epub')).toBe('urn:uuid:6a1f2c9e-3b4d-5e6f-8a7b-9c0d1e2f3a4b');
    write('The final title');
    expect(await epub('b.epub')).toBe('urn:uuid:6a1f2c9e-3b4d-5e6f-8a7b-9c0d1e2f3a4b');
    // A part of the book keeps the whole book's identifier.
    write('The final title', 'isbn: 978-84-376-0494-7\n');
    expect(await epub('c.epub', '--chapters', '2')).toBe('urn:isbn:9788437604947');
    expect(await epub('d.epub', '--identifier', 'https://example.org/rivers')).toBe('https://example.org/rivers');
  }, 60_000);

  it('pack --identifier writes it into preset.json', async () => {
    const dir = mkdtempSync(join(tmpdir(), 'postext-cli-2414-'));
    writeFileSync(join(dir, 'book.md'), '# One\n\nText.\n');
    expect(run(['pack', 'book.md', '--identifier', 'urn:isbn:9788437604947', '--no-auto-thumbnail', '-o', 'b.postext', '-q', '--offline'], dir).code).toBe(0);
    const { unzipSync, strFromU8 } = await import(Bun.resolveSync('fflate', EPUB)) as {
      unzipSync: (b: Uint8Array) => Record<string, Uint8Array>;
      strFromU8: (b: Uint8Array) => string;
    };
    const manifest = JSON.parse(strFromU8(unzipSync(new Uint8Array(readFileSync(join(dir, 'b.postext'))))['preset.json']!)) as { identifier?: string };
    expect(manifest.identifier).toBe('urn:isbn:9788437604947');
    // And `postext epub` reads it back from the bundle.
    expect(run(['epub', 'b.postext', '-o', 'b.epub', '--offline', '-q'], dir).code).toBe(0);
    expect(await identifierOf(join(dir, 'b.epub'))).toBe('urn:isbn:9788437604947');
  }, 60_000);
});
