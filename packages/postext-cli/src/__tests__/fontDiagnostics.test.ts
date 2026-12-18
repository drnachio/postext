// #2415: `postext check` in a container or CI runner. Every face the pages
// fell back to is listed in `--json` (`fonts.fallbacks`: the face asked
// for, the face that set it, where it is first set), and `--strict` fails
// on a fallback the book does not mean; an opt-in office-printer margin
// reports what such a printer leaves unprinted.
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

interface Report {
  warnings: { kind: string; severity: string; message: string; at?: string; page?: string; data?: Record<string, unknown> }[];
  fonts?: { fallbacks: { kind: string; expected: boolean; requested: { family: string; weight: number; style: string }; resolved?: { family: string; weight?: number; style?: string; source?: string }; characters?: string[]; at?: string; page?: string }[]; unexpected: number };
  check?: { errors: number; warnings: number; passed: boolean };
}

function book(config: unknown): string {
  const dir = mkdtempSync(join(tmpdir(), 'postext-cli-fonts-'));
  mkdirSync(join(dir, 'ch'));
  writeFileSync(join(dir, 'ch', '01.md'), '# One\n\nPlain text in the body.\n');
  writeFileSync(join(dir, 'ch', '02.md'), '# Two\n\nMore text, with a **bold** word.\n');
  writeFileSync(join(dir, 'config.json'), JSON.stringify(config));
  return dir;
}

const check = (dir: string, ...more: string[]) => {
  const r = run(['check', 'ch', '--config', 'config.json', '--offline', '--json', ...more], dir);
  return { code: r.code, report: JSON.parse(r.stdout) as Report };
};

const openSans = (weight: number | string) => readFileSync(resolve(import.meta.dir, '..', '..', 'fonts', `OpenSans-${weight}.ttf`));

describe('font fallback diagnostics (#2415)', () => {
  it('reports a family found nowhere with the face asked for, the face that set it and where; --strict fails', () => {
    const dir = book({ bodyText: { fontFamily: 'Nowhere Serif' } });
    const { code, report } = check(dir);
    expect(code).toBe(0);
    const missing = report.warnings.find((w) => w.kind === 'missingFont');
    expect(missing).toBeDefined();
    expect(missing!.at).toBe('ch/01.md:3');
    expect(missing!.page).toBe('1');
    expect(missing!.data).toMatchObject({ family: 'Nowhere Serif', resolved: { family: 'EB Garamond', source: 'fallback' } });
    expect(missing!.data!.requested).toContainEqual({ family: 'Nowhere Serif', weight: 400, style: 'normal' });
    const records = report.fonts!.fallbacks.filter((f) => f.requested.family === 'Nowhere Serif');
    expect(records.length).toBeGreaterThan(0);
    expect(records[0]).toMatchObject({ kind: 'missingFamily', expected: false, resolved: { family: 'EB Garamond', source: 'fallback' }, at: 'ch/01.md:3', page: '1' });
    // The bold is first set in the second chapter.
    expect(records.find((f) => f.requested.weight === 700)?.at).toBe('ch/02.md:3');
    expect(report.fonts!.unexpected).toBeGreaterThan(0);
    const strict = check(dir, '--strict');
    expect(strict.code).toBe(3);
    expect(strict.report.check).toMatchObject({ passed: false });
  }, 60_000);

  it('passes --strict when every face is there', () => {
    const dir = book({});
    const { code, report } = check(dir, '--strict');
    expect(code).toBe(0);
    expect(report.fonts).toMatchObject({ fallbacks: [], unexpected: 0 });
  }, 60_000);

  it('reports a weight the family ships that was not loaded, with data; lists a weight it does not ship as expected', () => {
    const dir = book({ bodyText: { fontFamily: 'Open Sans', boldFontWeight: 600 }, headings: { fontFamily: 'Open Sans', fontWeight: 800 } });
    mkdirSync(join(dir, 'fd'));
    for (const face of [400, '400i', 700]) writeFileSync(join(dir, 'fd', `OpenSans-${face}.ttf`), openSans(face));
    // The cache's record: the family ships a 600, not an 800.
    mkdirSync(join(dir, '.cache', 'fonts', 'open-sans'), { recursive: true });
    writeFileSync(join(dir, '.cache', 'fonts', 'open-sans', 'meta.json'), JSON.stringify({ available: true, weights: [300, 400, 600, 700], styles: ['normal', 'italic'], checkedAt: Date.now(), v: 2 }));
    const { report } = check(dir, '--font-dir', 'fd');
    const notLoaded = report.warnings.filter((w) => w.kind === 'fontFallback');
    expect(notLoaded).toHaveLength(1);
    expect(notLoaded[0]!.message).toContain('Open Sans 600');
    // First set by the running head of page 1 (its default weight is the
    // body's bold): a page, no source line.
    expect(notLoaded[0]!.page).toBe('1');
    expect(notLoaded[0]!.data).toMatchObject({ requested: { family: 'Open Sans', weight: 600, style: 'normal' }, resolved: { family: 'Open Sans', weight: 700, style: 'normal', source: 'font-dir' } });
    const byKind = (kind: string) => report.fonts!.fallbacks.filter((f) => f.kind === kind);
    expect(byKind('faceNotLoaded')).toMatchObject([{ expected: false, requested: { weight: 600 } }]);
    // The 800 the family does not ship is set in its 700, as a browser does.
    expect(byKind('faceSubstituted')).toMatchObject([{ expected: true, requested: { family: 'Open Sans', weight: 800 }, resolved: { weight: 700 }, at: 'ch/01.md:1' }]);
    expect(report.fonts!.unexpected).toBe(1);
  }, 60_000);

  it('places a glyph fallback at the first paragraph that sets it', async () => {
    const { minimalFont } = await import('../../../postext/src/fonts/minimalFont');
    const dir = book({ bodyText: { fontFamily: 'Subset Sans' }, headings: { fontFamily: 'Subset Sans', fontWeight: 400 } });
    writeFileSync(join(dir, 'ch', '02.md'), '# Two\n\nAn arrow → here.\n');
    mkdirSync(join(dir, 'fd'));
    writeFileSync(join(dir, 'fd', 'SubsetSans.ttf'), minimalFont({ family: 'Subset Sans', ranges: [[0x20, 0x7e]], advanceEm: 0.5 }));
    const { report } = check(dir, '--font-dir', 'fd');
    const glyph = report.warnings.find((w) => w.kind === 'glyphFallback');
    expect(glyph).toMatchObject({ severity: 'warning', at: 'ch/02.md:3' });
    expect(glyph!.data).toMatchObject({ characters: ['→'], requested: { family: 'Subset Sans', weight: 400, style: 'normal' } });
    expect(report.fonts!.fallbacks.find((f) => f.kind === 'glyph')).toMatchObject({ expected: false, characters: ['→'], at: 'ch/02.md:3' });
    const at = report.warnings.find((w) => w.kind === 'glyphFallbackAt');
    expect(at).toMatchObject({ at: 'ch/02.md:3', data: { characters: ['→'] } });
    expect(check(dir, '--font-dir', 'fd', '--strict').code).toBe(3);
  }, 60_000);
});

describe('office-printer margin (#2415)', () => {
  const tight = (preflight?: unknown) => ({
    page: { width: { value: 150, unit: 'mm' }, height: { value: 200, unit: 'mm' }, margins: { top: { value: 5, unit: 'mm' }, bottom: { value: 5, unit: 'mm' }, left: { value: 5, unit: 'mm' }, right: { value: 5, unit: 'mm' } } },
    ...(preflight ? { print: { preflight } } : {}),
  });

  it('is silent when unset', () => {
    const { report } = check(book(tight()));
    expect(report.warnings.filter((w) => w.kind === 'preflight.officeMargin')).toEqual([]);
  }, 60_000);

  it('warns with the page and the element when the text enters the margin; --strict fails', () => {
    const dir = book(tight({ minOfficeMargin: { value: 8, unit: 'mm' } }));
    const { code, report } = check(dir);
    expect(code).toBe(0);
    const office = report.warnings.filter((w) => w.kind === 'preflight.officeMargin');
    expect(office.length).toBeGreaterThan(0);
    const first = office[0]!;
    expect(first).toMatchObject({ severity: 'warning', page: '1', at: 'ch/01.md:1' });
    expect(first.data).toMatchObject({ element: 'text', part: 'text', marginMm: 8 });
    expect(first.data!.distanceMm as number).toBeLessThan(8);
    expect(first.message).toContain('element text');
    expect(check(dir, '--strict').code).toBe(3);
  }, 60_000);
});
