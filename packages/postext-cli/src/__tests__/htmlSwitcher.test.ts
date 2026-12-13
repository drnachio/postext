// `postext html --switcher` (#1986): every variant on one page, each laid
// out on its own, with a switcher; the fonts and pictures written once.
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

const CONFIG = {
  conditions: {
    axes: { audience: { values: ['student', 'teacher'], labels: { student: "Student's book", teacher: "Teacher's edition" } } },
    variants: { student: { audience: 'student' }, teacher: { audience: 'teacher' } },
  },
};

const PNG = Uint8Array.from(atob('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg=='), (c) => c.charCodeAt(0));

function book(config: unknown = CONFIG): string {
  const dir = mkdtempSync(join(tmpdir(), 'postext-switcher-'));
  mkdirSync(join(dir, 'ch'));
  mkdirSync(join(dir, 'pics'));
  writeFileSync(join(dir, 'pics', 'dot.png'), PNG);
  writeFileSync(join(dir, 'config.json'), JSON.stringify(config));
  writeFileSync(join(dir, 'ch', '01.md'), '# Notes\n\nShared text.\n\n::resource{id="dot"}\n\n:::when{teacher}\nAnswer key for the teacher.\n:::\n\n:::when{student}\nExercise for the student.\n:::\n');
  return dir;
}

const count = (hay: string, needle: string) => hay.split(needle).length - 1;
const dataUris = (html: string) => [...html.matchAll(/data:image\/png;base64,[A-Za-z0-9+/=]+/g)].map((m) => m[0]);

describe('postext html --switcher', () => {
  it('writes one page with every variant, the fonts and the pictures once', () => {
    const dir = book();
    const r = run(['html', 'ch', '--config', 'config.json', '--resources', 'pics', '--switcher', '-o', 'out/book.html', '--offline', '--json'], dir);
    expect(r.code).toBe(0);
    const report = JSON.parse(r.stdout) as { ok: boolean; versions: { variant: string; label: string; pages: number }[]; outputs: { kind: string; path: string }[] };
    expect(report.versions.map((v) => `${v.variant}:${v.label}`)).toEqual(["student:Student's book", "teacher:Teacher's edition"]);
    expect(report.outputs).toEqual([expect.objectContaining({ kind: 'html', path: 'out/book.html' })]);
    const html = readFileSync(join(dir, 'out/book.html'), 'utf8');
    const main = html.slice(html.indexOf('<main'), html.indexOf('</main>'));
    expect(main).toContain('>Exercise<');
    expect(main).not.toContain('>teacher.<');
    expect(html.slice(html.indexOf('<template'))).toContain('>teacher.<');
    expect(html).toContain('<template data-pt-version="teacher">');
    expect(html).toContain('<option value="teacher">Teacher\'s edition</option>');
    expect(html).toContain('<label id="pt-version-label" for="pt-version">Version</label>');
    // Each face once, the picture once though both versions show it.
    const faces = [...html.matchAll(/@font-face\{[^}]*\}/g)].map((m) => m[0]);
    expect(new Set(faces).size).toBe(faces.length);
    expect(faces.length).toBeGreaterThan(0);
    expect(dataUris(html).length).toBe(1);
    expect(count(html, 'pt-asset:')).toBeGreaterThanOrEqual(1);
  }, 60_000);

  it('opens with --variant, lists --variants in their order, and shares files beside the page', () => {
    const dir = book();
    expect(run(['html', 'ch', '--config', 'config.json', '--switcher', '--variants', 'teacher,student', '--variant', 'student', '-o', 'b.html', '--offline', '-q'], dir).code).toBe(0);
    const html = readFileSync(join(dir, 'b.html'), 'utf8');
    expect(html.indexOf('<option value="teacher"')).toBeLessThan(html.indexOf('<option value="student"'));
    expect(html).toContain('<option value="student" selected>');
    expect(html).toContain('<template data-pt-version="teacher">');
    expect(run(['html', 'ch', '--config', 'config.json', '--resources', 'pics', '--switcher', '-o', 'site/', '--offline', '-q'], dir).code).toBe(0);
    const site = readFileSync(join(dir, 'site/index.html'), 'utf8');
    expect(site.match(/src="assets\/[^"]*dot[^"]*"/g)?.length).toBe(2);
    expect(site).not.toMatch(/pt-asset:\d/);
  }, 60_000);

  it('refuses a book with no variants, --review-conditions and an unknown --variant', () => {
    const dir = book({});
    expect(run(['html', 'ch', '--config', 'config.json', '--switcher', '-o', 'b.html', '--offline', '-q'], dir).code).toBe(2);
    const two = book();
    expect(run(['html', 'ch', '--config', 'config.json', '--switcher', '--review-conditions', '-o', 'b.html', '--offline', '-q'], two).code).toBe(2);
    expect(run(['html', 'ch', '--config', 'config.json', '--switcher', '--variants', 'teacher', '--variant', 'student', '-o', 'b.html', '--offline', '-q'], two).code).toBe(2);
  }, 60_000);
});
