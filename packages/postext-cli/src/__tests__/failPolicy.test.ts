// #2426: the commands that write outputs fail the run like `postext check`
// does: --strict on any warning, --fail-on on the problems it names (a
// diagram's, or a warning kind). The outputs are still written. And a
// Mermaid fence opening with a multi-line %%{init}%% draws.
import { describe, expect, it } from 'bun:test';
import { existsSync, mkdirSync, mkdtempSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';

const MAIN = resolve(import.meta.dir, '..', 'main.ts');
const cmd = process.env.POSTEXT_BIN ? [resolve(process.env.POSTEXT_BIN)] : [process.execPath, MAIN];

function run(args: string[], cwd: string) {
  const r = Bun.spawnSync([...cmd, ...args, '--offline'], { cwd, env: { ...process.env, NO_COLOR: '1', SOURCE_DATE_EPOCH: '1700000000', POSTEXT_CACHE_DIR: join(cwd, '.cache') } });
  return { code: r.exitCode, stdout: r.stdout.toString(), stderr: r.stderr.toString() };
}

const INIT = "%%{init: {\n  'theme': 'base'\n}}%%\nflowchart LR\n  A[Start] --> B[End]\n";

function book(diagram: string): string {
  const dir = mkdtempSync(join(tmpdir(), 'postext-cli-2426-'));
  mkdirSync(join(dir, 'ch'));
  writeFileSync(join(dir, 'ch', '01.md'), `# One\n\nBefore.\n\n\`\`\`mermaid\n${diagram}\`\`\`\n\nAfter.\n`);
  return dir;
}

type Report = { exitCode: number; warnings: { kind: string; data?: { problem?: string } }[]; failPolicy?: { failing: number; passed: boolean } };
const problems = (r: Report) => r.warnings.filter((w) => w.kind === 'diagram').map((w) => w.data?.problem);

describe('--strict and --fail-on on the output commands (#2426)', () => {
  it('a multi-line %%{init}%% draws: no syntax error, the pdf passes --fail-on syntaxError', () => {
    const dir = book(INIT);
    const r = run(['pdf', 'ch', '-o', 'book.pdf', '--json', '--fail-on', 'syntaxError'], dir);
    const report = JSON.parse(r.stdout) as Report;
    expect(problems(report)).not.toContain('syntaxError');
    expect(r.code).toBe(0);
    expect(report.failPolicy?.passed).toBe(true);
  }, 90_000);

  it('a diagram that does not draw fails pdf --fail-on syntaxError, the PDF still written', () => {
    const dir = book('flowchart LR\n  A --> B\n  ((( nonsense\n');
    const plain = run(['pdf', 'ch', '-o', 'plain.pdf', '-q'], dir);
    expect(plain.code).toBe(0);
    const r = run(['pdf', 'ch', '-o', 'book.pdf', '--json', '--fail-on', 'syntaxError'], dir);
    const report = JSON.parse(r.stdout) as Report;
    expect(problems(report)).toContain('syntaxError');
    expect(r.code).toBe(3);
    expect(report.exitCode).toBe(3);
    expect(existsSync(join(dir, 'book.pdf'))).toBe(true);
    // Another problem named: the run passes; the long form names it too.
    expect(run(['pdf', 'ch', '-o', 'book.pdf', '-q', '--fail-on', 'hairline'], dir).code).toBe(0);
    expect(run(['pdf', 'ch', '-o', 'book.pdf', '-q', '--fail-on', 'diagram.syntaxError'], dir).code).toBe(3);
    // --strict fails html too, and check takes --fail-on.
    expect(run(['html', 'ch', '-o', 'book.html', '-q', '--strict'], dir).code).toBe(3);
    expect(run(['check', 'ch', '-q', '--fail-on', 'syntaxError'], dir).code).toBe(3);
  }, 120_000);

  it('a --fail-on that names nothing is a usage error before the layout', () => {
    const dir = book(INIT);
    const r = run(['pdf', 'ch', '-o', 'book.pdf', '--fail-on', 'bad name!'], dir);
    expect(r.code).toBe(2);
    expect(existsSync(join(dir, 'book.pdf'))).toBe(false);
  }, 60_000);
});
