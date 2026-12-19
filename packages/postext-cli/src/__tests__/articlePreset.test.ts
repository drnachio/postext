// The article preset (#2432): a one-chapter technical paper in GitHub-
// flavoured Markdown — a long H1, wrapped code, a Mermaid diagram, an SVG
// plot, a pipe table — passes `postext check --strict` with no warning.
import { describe, expect, it } from 'bun:test';
import { mkdirSync, mkdtempSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { STARTER_PRESETS } from 'postext';
import { Options, UsageError } from '../args';
import { loadBook } from '../input';
import type { Reporter } from '../log';

const MAIN = resolve(import.meta.dir, '..', 'main.ts');
const cmd = process.env.POSTEXT_BIN ? [resolve(process.env.POSTEXT_BIN)] : [process.execPath, MAIN];
const reporter = { warn: () => {}, detail: () => {}, data: {} } as unknown as Reporter;

const PLOT = '<svg xmlns="http://www.w3.org/2000/svg" width="400" height="700" viewBox="0 0 400 700"><rect x="10" y="10" width="380" height="680" fill="none" stroke="#000" stroke-width="2"/><polyline points="20,680 100,500 200,300 380,40" fill="none" stroke="#000" stroke-width="3"/></svg>';
const words = (n: number, from = 0) => `${Array.from({ length: n }, (_, k) => `word${from + k}`).join(' ')}.`;

function paper(): { dir: string; md: string } {
  const dir = mkdtempSync(join(tmpdir(), 'postext-article-'));
  mkdirSync(join(dir, 'figures'));
  writeFileSync(join(dir, 'figures', 'plot.svg'), PLOT);
  const md = join(dir, 'paper.md');
  writeFileSync(md, [
    '# A Field Study of Deterministic Typesetting Pipelines for Technical White Papers Produced Headlessly by Command-Line Tools and AI Agents',
    '',
    'Jane Doe  ',
    'Example Lab  ',
    'December 2026',
    '',
    '## Introduction',
    '',
    `${words(180)} The model is $E = mc^2$.`,
    '',
    '![A tall plot of the measurements](figures/plot.svg)',
    '',
    words(200, 200),
    '',
    '```mermaid',
    'graph TD',
    '  A[Source] --> B[Parse]',
    '  B --> C[Layout]',
    '```',
    '',
    '| Stage | Time |',
    '|:------|-----:|',
    '| Parse | 12 ms |',
    '| Layout | 80 ms |',
    '',
    '```python',
    'def a_function_with_a_rather_long_signature(first_argument, second_argument, third_argument, fourth):',
    '    return first_argument + second_argument + third_argument + fourth',
    '```',
    '',
    words(250, 500),
    '',
  ].join('\n'));
  return { dir, md };
}

function check(args: string[]) {
  const run = Bun.spawnSync([...cmd, 'check', ...args, '--strict', '--offline', '--json'], { stdout: 'pipe', stderr: 'pipe' });
  return { code: run.exitCode, out: run.stdout.toString(), err: run.stderr.toString() };
}

describe('--preset article (#2432)', () => {
  it('starts the book from the preset, under its own settings', async () => {
    const { dir, md } = paper();
    const book = await loadBook([md], new Options({ preset: 'whitepaper', resources: join(dir, 'figures') }), reporter);
    expect(book.config.bodyText?.indentAfterHeading).toBe(false);
    expect(book.config.markdown?.figurePlacement).toBe('auto');
    expect(book.config.layout?.floatsAtCitingPage).toBe(true);
    expect(book.config.header?.elements?.some((e) => e.kind === 'text' && e.content?.includes('{chapterTitle}'))).toBe(false);
    writeFileSync(join(dir, 'own.json'), JSON.stringify({ markdown: { figurePlacement: 'top' } }));
    const own = await loadBook([md], new Options({ preset: 'article', config: join(dir, 'own.json') }), reporter);
    expect(own.config.markdown?.figurePlacement).toBe('top');
    expect(own.config.layout?.floatsAtCitingPage).toBe(true);
  });

  it('names the presets there are when one is unknown', async () => {
    const { md } = paper();
    await expect(loadBook([md], new Options({ preset: 'novel' }), reporter)).rejects.toThrow(UsageError);
    expect(STARTER_PRESETS.map((p) => p.id)).toContain('article');
  });

  it('passes check --strict on a technical paper with no warning', () => {
    const { dir, md } = paper();
    const run = check([md, '--resources', join(dir, 'figures'), '--preset', 'article']);
    const report = JSON.parse(run.out) as { warnings: Array<{ kind: string; severity: string }> };
    // A face the runner has not cached (offline CI: the code font) is the
    // machine's, not the preset's: every other warning counts.
    const counted = report.warnings.filter((w) => w.severity !== 'info' && w.kind !== 'missingFont');
    expect(counted).toEqual([]);
    expect(run.code).toBe(report.warnings.some((w) => w.kind === 'missingFont') ? 3 : 0);
  }, 120000);

  it('keeps the code marks readable: the old grey fails the contrast check', () => {
    const { dir, md } = paper();
    writeFileSync(join(dir, 'old.json'), JSON.stringify({ codeStyle: { lineNumberColor: { hex: '#8a8a8a', model: 'hex' } } }));
    const run = check([md, '--resources', join(dir, 'figures'), '--preset', 'article', '--config', join(dir, 'old.json')]);
    const report = JSON.parse(run.out) as { warnings: Array<{ kind: string }> };
    expect(report.warnings.map((w) => w.kind)).toContain('contrast.lowContrast');
    expect(run.code).not.toBe(0);
  }, 120000);
});
