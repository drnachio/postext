// `postext brf` and `postext build --brf` (#1977): the BRF of a small
// book, its page size from the options, and the PEF of the same pages.
import { describe, expect, it } from 'bun:test';
import { mkdirSync, mkdtempSync, readFileSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';

const MAIN = resolve(import.meta.dir, '..', 'main.ts');
const cmd = process.env.POSTEXT_BIN ? [resolve(process.env.POSTEXT_BIN)] : [process.execPath, MAIN];

function run(args: string[], cwd: string) {
  const r = Bun.spawnSync([...cmd, ...args], { cwd, env: { ...process.env, NO_COLOR: '1', POSTEXT_CACHE_DIR: join(cwd, '.cache') } });
  return { code: r.exitCode, stdout: r.stdout.toString(), stderr: r.stderr.toString() };
}

function book(): string {
  const dir = mkdtempSync(join(tmpdir(), 'postext-brf-'));
  writeFileSync(join(dir, 'ch1.md'), '# First chapter\n\nThe cat and the dog ate 3 apples.\n\n- one item\n- another item\n');
  return dir;
}

describe('postext brf', () => {
  it('writes the book in braille on pages of the size asked for', () => {
    const dir = book();
    const r = run(['brf', 'ch1.md', '-o', 'book.brf', '--cells', '30', '--lines', '12', '--grade', '2', '--offline', '--json'], dir);
    expect(r.code).toBe(0);
    const report = JSON.parse(r.stdout) as { outputs: { kind: string }[] };
    expect(report.outputs.map((o) => o.kind)).toEqual(['brf']);
    const brf = readFileSync(join(dir, 'book.brf'), 'latin1');
    expect(brf).toContain('  ,! CAT & ! DOG ATE #C\r\nAPPLES4');
    const pages = brf.split('\f').filter((p) => p.length > 0);
    for (const page of pages) {
      const lines = page.split('\r\n').slice(0, -1);
      expect(lines).toHaveLength(12);
      for (const line of lines) expect(line.length).toBeLessThanOrEqual(30);
    }
    expect(/[^\x20-\x7e\r\n\f]/.test(brf)).toBe(false);
  }, 60_000);
  it('writes a PEF for a .pef file, and from build --brf', () => {
    const dir = book();
    expect(run(['brf', 'ch1.md', '-o', 'book.pef', '--offline'], dir).code).toBe(0);
    expect(readFileSync(join(dir, 'book.pef'), 'utf8')).toContain('<pef ');
    const r = run(['build', 'ch1.md', '--brf', 'built.brf', '--braille-cells', '32', '--offline'], dir);
    expect(r.code).toBe(0);
    expect(readFileSync(join(dir, 'built.brf'), 'latin1')).toContain('APPLES4');
  }, 60_000);
  it('writes the citations and the list of works of the print', () => {
    const dir = book();
    const works = '---\nreferences:\n  - {id: ann, type: book, title: Salt, issued: {year: 2020}, author: [{family: Ann, given: Mary}]}\n---\n';
    writeFileSync(join(dir, 'cited.md'), `${works}One [@ann, p. 3].\n`);
    const r = run(['brf', 'cited.md', '-o', 'cited.brf', '--offline', '--json'], dir);
    expect(r.code).toBe(0);
    expect(r.stdout).not.toContain('braille.');
    const brf = readFileSync(join(dir, 'cited.brf'), 'latin1');
    expect(brf).toContain('  ,ONE "<,ANN1 #BJBJ1 P4 #C">4');
    expect(brf).toContain('    ,REF');
    expect(brf).toContain(',ANN1 ,M4 "<#BJBJ">4');
  }, 60_000);
  it('writes the words of a chip and the notes of a verse', () => {
    const dir = book();
    writeFileSync(join(dir, 'verse.md'), 'A :chip[key **word**].\n\n:::verse\nOne[^n]\n:::\n\n[^n]: Two.\n');
    const r = run(['brf', 'verse.md', '-o', 'verse.brf', '--offline', '--json'], dir);
    expect(r.code).toBe(0);
    expect(r.stdout).not.toContain('braille.');
    const brf = readFileSync(join(dir, 'verse.brf'), 'latin1');
    expect(brf).toContain('  ,A KEY ^1WORD4\r\n\r\n,ONE"<#A">');
    expect(brf).toContain('"<#A"> ,TWO4');
  }, 60_000);
  it('writes once a table that the text only refers to', () => {
    const dir = book();
    const table = { model: { headerRowCount: 1, rows: [[{ content: 'Name' }], [{ content: 'Salt' }]] } };
    mkdirSync(join(dir, 'res'));
    writeFileSync(join(dir, 'res', 'resources.json'), JSON.stringify([{ id: 'tab', typeId: 'table', kind: 'table', caption: 'Values', table }]));
    writeFileSync(join(dir, 'cited.md'), 'One :ref{id="tab"}.\n\nTwo :ref{id="tab"}.\n');
    const r = run(['brf', 'cited.md', '--resources', 'res', '-o', 'cited.brf', '--offline', '--json'], dir);
    expect(r.code).toBe(0);
    const brf = readFileSync(join(dir, 'cited.brf'), 'latin1').replace(/\s+/g, ' ');
    expect(brf).toContain(',ONE ,TAB4 #A4 ,TABLE #A3 ,VALUES');
    expect(brf).toContain(',SALT ,TWO ,TAB4 #A4');
    expect(brf.split(',SALT')).toHaveLength(2);
  }, 60_000);
  it('writes the number and the title of a part', () => {
    const dir = book();
    writeFileSync(join(dir, 'part.md'), ':::part{number="2" title="The sea"}\nA tree.\n:::\n\nText.\n');
    const r = run(['brf', 'part.md', '-o', 'part.brf', '--offline', '--json'], dir);
    expect(r.code).toBe(0);
    const brf = readFileSync(join(dir, 'part.brf'), 'latin1').replace(/\s+/g, ' ');
    expect(brf).toContain('#B ,THE SEA ,A TREE4');
  }, 60_000);
});
