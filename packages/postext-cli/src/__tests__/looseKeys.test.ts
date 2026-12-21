// A loose config can lose keys while the in-memory archive removes defaults.
import { afterEach, describe, expect, it } from 'bun:test';
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';

const main = resolve(import.meta.dir, '..', 'main.ts');
const cmd = process.env.POSTEXT_BIN ? [resolve(process.env.POSTEXT_BIN)] : [process.execPath, main];
const files = new Set<string>();
const size = { value: 19, unit: 'pt' };
const body = { bodyText: { fontSzie: size } };
const layout = { layout: { guterWidth: size } };
const frame = { pageTemplates: [{ id: 'p', frames: [{ name: 'a', roatte: 5 }] }] };

function check(config: object, options = ['--strict'], chapters = 1) {
  const cwd = mkdtempSync(join(tmpdir(), 'postext-loose-config-'));
  files.add(cwd);
  const names = Array.from({ length: chapters }, (_, i) => String(i) + '.md');
  for (const name of names) writeFileSync(join(cwd, name), 'Sample.\n');
  writeFileSync(join(cwd, 'settings.json'), JSON.stringify(config));
  const result = Bun.spawnSync([...cmd, 'check', ...names, '--config', 'settings.json', '--offline', '--json', ...options], {
    cwd, env: { ...process.env, NO_COLOR: '1', POSTEXT_CACHE_DIR: join(cwd, '.cache') },
  });
  const doc = JSON.parse(result.stdout.toString()) as {
    ok: boolean;
    warnings: { kind: string; severity: string; message: string }[];
  };
  return { code: result.exitCode, ok: doc.ok, warnings: doc.warnings };
}

afterEach(() => {
  for (const dir of files) rmSync(dir, { recursive: true, force: true });
  files.clear();
});

describe('authored configuration of loose Markdown (#2560)', () => {
  it('reviews the original spelling, including keys that do not survive bundle creation', () => {
    const report = check({ ...body, ...layout });
    expect(report.code).toBe(3);
    expect(report.ok).toBeFalse();
    expect(report.warnings).toHaveLength(2);
    expect(report.warnings.map(w => w.kind)).toEqual(['unknownConfigKey', 'unknownConfigKey']);
    expect(report.warnings.map(w => w.severity)).toEqual(['warning', 'warning']);
    expect(report.warnings[0]?.message).toContain('layout.guterWidth: unknown setting "guterWidth"');
    expect(report.warnings[0]?.message).toContain('did you mean "gutterWidth"');
    expect(report.warnings[1]?.message).toContain('bodyText.fontSzie: unknown setting "fontSzie"');
    expect(report.warnings[1]?.message).toContain('did you mean "fontSize"');
  });
  it('reports a surviving frame typo and a repeated override only once across two chapters', () => {
    const flags = ['--strict', '--set', 'bodyText.fontSzie=' + JSON.stringify(size)];
    const { code, warnings } = check({ ...body, ...frame }, flags, 2);
    expect(code).toBe(3);
    expect(warnings).toHaveLength(2);
    expect(warnings.filter(w => w.message.includes('bodyText.fontSzie'))).toHaveLength(1);
    expect(warnings.filter(w => w.message.includes('/pageTemplates/0/frames/0/roatte'))).toHaveLength(1);
  });
  it('accepts a manifest wrapper and respects the selected failure policy', () => {
    const wrapped = { name: 'Sample', config: body };
    const soft = check(wrapped, []);
    expect(soft.code).toBe(0);
    expect(soft.ok).toBeTrue();
    expect(soft.warnings).toHaveLength(1);
    const hard = check(wrapped, ['--fail-on', 'unknownConfigKey']);
    expect(hard.code).toBe(3);
    expect(hard.ok).toBeFalse();
    expect(hard.warnings).toEqual(soft.warnings);
  });
  it('leaves corrected settings and editor schema annotations clean', () => {
    expect(check({ $schema: 'https://postext.dev/schema/config.json', bodyText: { fontSize: size }, layout: { gutterWidth: size } }))
      .toEqual({ ok: true, code: 0, warnings: [] });
  });
});
