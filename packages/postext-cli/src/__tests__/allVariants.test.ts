// Every variant of a book in one run (#1984): one file per variant, the
// JSON report listing them, a variant that fails while the others are
// written, and the names the files take.
import { describe, expect, it } from 'bun:test';
import { existsSync, mkdirSync, mkdtempSync, readFileSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { Options, UsageError } from '../args';
import { chosenVariants, variantOptions, variantPath } from '../variants/plan';

const MAIN = resolve(import.meta.dir, '..', 'main.ts');
const cmd = process.env.POSTEXT_BIN ? [resolve(process.env.POSTEXT_BIN)] : [process.execPath, MAIN];

function run(args: string[], cwd: string) {
  const r = Bun.spawnSync([...cmd, ...args], { cwd, env: { ...process.env, NO_COLOR: '1', POSTEXT_CACHE_DIR: join(cwd, '.cache') } });
  return { code: r.exitCode, stdout: r.stdout.toString(), stderr: r.stderr.toString() };
}

const CONFIG = {
  conditions: {
    axes: { audience: { values: ['student', 'teacher'] } },
    variants: { student: { audience: 'student' }, teacher: { audience: 'teacher' } },
  },
};

function book(): string {
  const dir = mkdtempSync(join(tmpdir(), 'postext-variants-'));
  mkdirSync(join(dir, 'ch'));
  writeFileSync(join(dir, 'config.json'), JSON.stringify(CONFIG));
  writeFileSync(join(dir, 'ch', '01.md'), '# Notes\n\nShared text.\n\n:::when{teacher}\nAnswer key for the teacher.\n:::\n\n:::when{student}\nExercise for the student.\n:::\n');
  return dir;
}

/** The words of a PDF, when poppler's pdftotext is installed. */
function pdfText(file: string): string | undefined {
  // Bun throws when the program is not on the PATH (as on CI).
  try {
    const r = Bun.spawnSync(['pdftotext', file, '-'], { stderr: 'ignore' });
    return r.exitCode === 0 ? r.stdout.toString() : undefined;
  } catch {
    return undefined;
  }
}

interface VariantEntry { variant: string; ok: boolean; pages?: number; outputs: { kind: string; path: string }[]; warnings: number; error?: string }

describe('variant file names', () => {
  it('puts the variant before the extension, in a pattern or where {variant} stands', () => {
    expect(variantPath('book.pdf', 'teacher')).toBe('book.teacher.pdf');
    expect(variantPath('out/book.pdf', 'teacher')).toBe(join('out', 'book.teacher.pdf'));
    expect(variantPath('out/site/', 'teacher')).toBe(join('out', 'site.teacher'));
    expect(variantPath('out/book.pdf', 'teacher', '{name}-{variant}.{ext}')).toBe(join('out', 'book-teacher.pdf'));
    expect(variantPath('out/site', 'teacher', '{variant}/{name}.{ext}')).toBe(join('out', 'teacher', 'site'));
    expect(variantPath('out/{variant}/book.pdf', 'teacher', '{name}.{ext}')).toBe('out/teacher/book.pdf');
    expect(() => variantPath('-', 'teacher')).toThrow(UsageError);
    expect(() => variantPath('book.pdf', 'teacher', '{name}.{ext}')).toThrow(UsageError);
  });

  it('picks the declared variants, or those listed, and refuses the rest', () => {
    const config = CONFIG as never;
    expect(chosenVariants(config, new Options({ 'all-variants': true }))).toEqual(['student', 'teacher']);
    expect(chosenVariants(config, new Options({ variants: 'teacher, student,teacher' }))).toEqual(['teacher', 'student']);
    expect(() => chosenVariants(config, new Options({ variants: 'teacher,nope' }))).toThrow(UsageError);
    expect(() => chosenVariants(config, new Options({ 'all-variants': true, variant: 'teacher' }))).toThrow(UsageError);
    expect(() => chosenVariants({} as never, new Options({ 'all-variants': true }))).toThrow(UsageError);
  });

  it('gives each variant its options: the variant named, its files, no run-wide options', () => {
    const own = variantOptions({ 'all-variants': true, 'out-pattern': '{variant}-{name}.{ext}', out: 'b.pdf', dpi: 72 }, 'teacher', { out: 'b.pdf' });
    expect(own).toEqual({ out: 'teacher-b.pdf', dpi: 72, variant: 'teacher' });
  });
});

describe('postext pdf --all-variants', () => {
  it('writes one PDF per variant, each with its own text, and lists them in --json', () => {
    const dir = book();
    const r = run(['pdf', 'ch', '--config', 'config.json', '--all-variants', '-o', 'out/book.pdf', '--offline', '--json'], dir);
    expect(r.code).toBe(0);
    const report = JSON.parse(r.stdout) as { ok: boolean; variants: VariantEntry[]; outputs: { path: string; bookVariant?: string }[] };
    expect(report.ok).toBe(true);
    expect(report.variants.map((v) => v.variant)).toEqual(['student', 'teacher']);
    for (const v of report.variants) {
      expect(v.ok).toBe(true);
      expect(v.pages).toBe(1);
      expect(v.outputs).toEqual([expect.objectContaining({ kind: 'pdf', path: `out/book.${v.variant}.pdf` })]);
    }
    expect(report.outputs.map((o) => o.bookVariant)).toEqual(['student', 'teacher']);
    const student = readFileSync(join(dir, 'out/book.student.pdf'));
    const teacher = readFileSync(join(dir, 'out/book.teacher.pdf'));
    expect(student.subarray(0, 5).toString()).toBe('%PDF-');
    expect(student.equals(teacher)).toBe(false);
    const studentText = pdfText(join(dir, 'out/book.student.pdf'));
    const teacherText = pdfText(join(dir, 'out/book.teacher.pdf'));
    if (studentText !== undefined && teacherText !== undefined) {
      expect(studentText).toContain('Exercise for the student');
      expect(studentText).not.toContain('Answer key');
      expect(teacherText).toContain('Answer key for the teacher');
      expect(teacherText).not.toContain('Exercise for the student');
    }
  }, 60_000);

  it('builds the other variants when one fails, and exits non-zero', () => {
    const dir = book();
    // A folder where the teacher's file goes: that one cannot be written.
    mkdirSync(join(dir, 'out', 'book.teacher.html'), { recursive: true });
    const r = run(['html', 'ch', '--config', 'config.json', '--variants', 'teacher,student', '-o', 'out/book.html', '--jobs', '2', '--offline', '--json'], dir);
    expect(r.code).toBe(1);
    const report = JSON.parse(r.stdout) as { ok: boolean; error: string; variants: VariantEntry[]; warnings: { kind: string; data?: { variant?: string } }[] };
    expect(report.ok).toBe(false);
    expect(report.error).toContain('teacher');
    const [teacher, student] = report.variants;
    expect(teacher!.ok).toBe(false);
    expect(teacher!.error).toBeDefined();
    expect(student!.ok).toBe(true);
    expect(readFileSync(join(dir, 'out/book.student.html'), 'utf8')).toContain('Exercise');
    expect(report.warnings.some((w) => w.kind === 'variantFailed' && w.data?.variant === 'teacher')).toBe(true);
  }, 60_000);

  it('names the files with --out-pattern, after the input without -o, and refuses stdout', () => {
    const dir = book();
    expect(run(['html', 'ch', '--config', 'config.json', '--all-variants', '-o', 'out/b.html', '--out-pattern', '{name}-{variant}.{ext}', '--offline', '-q'], dir).code).toBe(0);
    expect(existsSync(join(dir, 'out/b-student.html'))).toBe(true);
    expect(existsSync(join(dir, 'out/b-teacher.html'))).toBe(true);
    expect(run(['epub', 'ch', '--config', 'config.json', '--variants', 'teacher', '--offline', '-q'], dir).code).toBe(0);
    expect(existsSync(join(dir, 'ch.teacher.epub'))).toBe(true);
    expect(run(['pdf', 'ch', '--config', 'config.json', '--all-variants', '-o', '-', '--offline', '-q'], dir).code).toBe(2);
    expect(run(['pdf', 'ch', '--config', 'config.json', '--all-variants', '--variant', 'teacher', '--offline', '-q'], dir).code).toBe(2);
  }, 60_000);

  it('builds every variant of several outputs, with {variant} in the paths', () => {
    const dir = book();
    const r = run(['build', 'ch', '--config', 'config.json', '--all-variants', '--pdf', 'out/{variant}/book.pdf', '--html', 'out/{variant}/book.html', '--offline', '--json'], dir);
    expect(r.code).toBe(0);
    for (const v of ['student', 'teacher']) {
      expect(existsSync(join(dir, `out/${v}/book.pdf`))).toBe(true);
      expect(existsSync(join(dir, `out/${v}/book.html`))).toBe(true);
    }
    const report = JSON.parse(r.stdout) as { variants: VariantEntry[] };
    expect(report.variants.map((v) => v.outputs.map((o) => o.kind).sort())).toEqual([['html', 'pdf'], ['html', 'pdf']]);
    expect(run(['build', 'ch', '--config', 'config.json', '--all-variants', '--pdf', 'b.pdf', '--watch'], dir).code).toBe(2);
  }, 60_000);
});

describe('postext diff --all-variants', () => {
  it('compares each variant of the two books', () => {
    const dir = book();
    mkdirSync(join(dir, 'head'));
    writeFileSync(join(dir, 'head', '01.md'), readFileSync(join(dir, 'ch', '01.md'), 'utf8').replace('Answer key for the teacher.', 'A longer answer key for the teacher.'));
    const r = run(['diff', 'ch', 'head', '--config', 'config.json', '--all-variants', '--images', 'diff', '--summary', 'diff/summary.md', '--offline', '--json'], dir);
    expect(r.code).toBe(0);
    const report = JSON.parse(r.stdout) as { variants: { variant: string; diff: { changes: unknown[] } }[] };
    expect(report.variants.map((v) => [v.variant, v.diff.changes.length])).toEqual([['student', 0], ['teacher', 1]]);
    const summary = readFileSync(join(dir, 'diff/summary.md'), 'utf8');
    expect(summary).toContain('Page changes: student');
    expect(summary).toContain('teacher/page-001-changed.png');
    expect(existsSync(join(dir, 'diff/teacher/page-001-changed.png'))).toBe(true);
  }, 60_000);
});
