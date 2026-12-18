// #2427: `postext diagram` and `postext check` report a diagram config
// written by hand with the path of each slip, and a list given as an object
// map no longer stops the run.
import { describe, expect, it } from 'bun:test';
import { mkdirSync, mkdtempSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';

const MAIN = resolve(import.meta.dir, '..', 'main.ts');
const cmd = process.env.POSTEXT_BIN ? [resolve(process.env.POSTEXT_BIN)] : [process.execPath, MAIN];

function run(args: string[], cwd: string) {
  const r = Bun.spawnSync([...cmd, ...args, '--offline'], { cwd, env: { ...process.env, NO_COLOR: '1', SOURCE_DATE_EPOCH: '1700000000', POSTEXT_CACHE_DIR: join(cwd, '.cache') } });
  return { code: r.exitCode, stdout: r.stdout.toString(), stderr: r.stderr.toString() };
}

type Report = { warnings: { kind: string; message: string; data?: { path?: string; suggestion?: string } }[] };

function project(): string {
  const dir = mkdtempSync(join(tmpdir(), 'postext-cli-2427-'));
  writeFileSync(join(dir, 'flow.mmd'), 'flowchart LR\n  A --> B\n');
  writeFileSync(join(dir, 'config.json'), JSON.stringify({
    $schema: 'https://postext.dev/schema/config.json',
    code: { fontSize: { value: 8, unit: 'pt' } },
    diagrams: { fontFamily: 'Inter', classes: { neutral: { fill: { hex: '#eeeeee' } } } },
  }));
  mkdirSync(join(dir, 'ch'));
  writeFileSync(join(dir, 'ch', '01.md'), '# One\n\n```mermaid\nflowchart LR\n  A --> B\n```\n');
  return dir;
}

describe('diagram config warnings (#2427)', () => {
  it('postext diagram draws and reports the slips with their paths', () => {
    const dir = project();
    const r = run(['diagram', 'flow.mmd', '--config', 'config.json', '-o', 'flow.svg', '--json'], dir);
    expect(r.code).toBe(0);
    const w = (JSON.parse(r.stdout) as Report).warnings;
    expect(w).toContainEqual(expect.objectContaining({ kind: 'configTypeMismatch', data: expect.objectContaining({ path: 'diagrams.classes' }) }));
    expect(w).toContainEqual(expect.objectContaining({ kind: 'unknownConfigKey', data: expect.objectContaining({ path: 'diagrams.fontFamily', suggestion: 'font.family' }) }));
    expect(w.some((x) => x.data?.path === '$schema')).toBe(false);
    // --strict fails on them.
    expect(run(['diagram', 'flow.mmd', '--config', 'config.json', '-o', 'flow.svg', '-q', '--strict'], dir).code).toBe(3);
  }, 60_000);

  it('postext check lays the book out and names code → codeStyle', () => {
    const dir = project();
    const r = run(['check', 'ch', '--config', 'config.json', '--json'], dir);
    expect(r.code).toBe(0);
    const w = (JSON.parse(r.stdout) as Report).warnings;
    expect(w.find((x) => x.kind === 'unknownConfigKey' && x.message.startsWith('code:'))?.message).toContain('did you mean "codeStyle"');
    expect(w.some((x) => x.kind === 'configTypeMismatch')).toBe(true);
  }, 60_000);
});
