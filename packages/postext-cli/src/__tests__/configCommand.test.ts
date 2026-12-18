// #2428: `postext config --json-schema` prints the configuration's JSON
// Schema (whole, or one section's), and `--effective` what a book's or a
// --config file's configuration comes to with every default filled in.
import { describe, expect, it } from 'bun:test';
import { mkdirSync, mkdtempSync, readFileSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';

const MAIN = resolve(import.meta.dir, '..', 'main.ts');
const cmd = process.env.POSTEXT_BIN ? [resolve(process.env.POSTEXT_BIN)] : [process.execPath, MAIN];

function run(args: string[], cwd: string) {
  const r = Bun.spawnSync([...cmd, ...args, '--offline'], { cwd, env: { ...process.env, NO_COLOR: '1', POSTEXT_CACHE_DIR: join(cwd, '.cache') } });
  return { code: r.exitCode, stdout: r.stdout.toString(), stderr: r.stderr.toString() };
}

function project(): string {
  const dir = mkdtempSync(join(tmpdir(), 'postext-cli-2428-'));
  writeFileSync(join(dir, 'config.json'), JSON.stringify({
    $schema: 'https://postext.dev/schemas/postext-config.schema.json',
    diagrams: { theme: 'ink', node: { stroke: { hex: '#1f3a5f', model: 'hex' } } },
    codeStyle: { fontFamily: 'JetBrains Mono' },
  }));
  mkdirSync(join(dir, 'ch'));
  writeFileSync(join(dir, 'ch', '01.md'), '# One\n\nSome words.\n');
  return dir;
}

type Schema = { $schema: string; $id?: string; properties: Record<string, unknown>; $defs: Record<string, unknown>; 'x-postext-configVersion': number };

describe('postext config (#2428)', () => {
  it('--json-schema prints the schema the site serves', () => {
    const dir = project();
    const r = run(['config', '--json-schema'], dir);
    expect(r.code).toBe(0);
    const schema = JSON.parse(r.stdout) as Schema;
    expect(schema.$schema).toBe('https://json-schema.org/draft/2020-12/schema');
    expect(schema['x-postext-configVersion']).toBeGreaterThan(26);
    expect(Object.keys(schema.properties)).toContain('diagrams');
    const served = JSON.parse(readFileSync(resolve(import.meta.dir, '..', '..', '..', '..', 'apps', 'web', 'public', 'schemas', `postext-config.v${schema['x-postext-configVersion']}.schema.json`), 'utf8')) as Schema;
    expect(schema).toEqual(served);
    // -o writes it to a file.
    expect(run(['config', '--json-schema', '-o', 'schema.json', '-q'], dir).code).toBe(0);
    expect(JSON.parse(readFileSync(join(dir, 'schema.json'), 'utf8'))).toEqual(served);
  }, 60_000);

  it('--json-schema --section diagrams: the section with the definitions it uses', () => {
    const dir = project();
    const schema = JSON.parse(run(['config', '--json-schema', '--section', 'diagrams'], dir).stdout) as Schema & { $ref: string };
    expect(schema.$ref).toBe('#/$defs/DiagramsConfig');
    expect(Object.keys(schema.$defs)).toEqual(expect.arrayContaining(['DiagramsConfig', 'DiagramClassConfig', 'DiagramFontConfig', 'Dimension', 'ColorValue']));
    expect(Object.keys(schema.$defs)).not.toContain('PageConfig');
  }, 60_000);

  it('--effective of a --config file: every default filled in, the file\'s settings over them', () => {
    const dir = project();
    const r = run(['config', '--effective', '--config', 'config.json'], dir);
    expect(r.code).toBe(0);
    const effective = JSON.parse(r.stdout) as { page: { sizePreset?: string }; codeStyle: { fontFamily: string }; diagrams: { theme: string; node: { stroke: unknown }; font: { family: string } } };
    expect(effective.page.sizePreset).toBeDefined();
    expect(effective.codeStyle.fontFamily).toBe('JetBrains Mono');
    expect(effective.diagrams.theme).toBe('ink');
    expect(effective.diagrams.node.stroke).toEqual({ hex: '#1f3a5f', model: 'hex' });
    expect(effective.diagrams.font.family).toBe('body');
  }, 60_000);

  it('--effective of a book --section diagrams, and a setting inside one', () => {
    const dir = project();
    const r = run(['config', '--effective', 'ch', '--config', 'config.json', '--section', 'diagrams', '--json'], dir);
    expect(r.code).toBe(0);
    const report = JSON.parse(r.stdout) as { ok: boolean; section: string; effective: Record<string, unknown> };
    expect(report.ok).toBe(true);
    expect(report.section).toBe('diagrams');
    expect(report.effective.theme).toBe('ink');
    expect(report.effective.classes).toEqual([]);
    const font = JSON.parse(run(['config', '--effective', '--section', 'diagrams.font'], dir).stdout) as Record<string, unknown>;
    expect(font.family).toBe('body');
  }, 60_000);

  it('a section the configuration has not, or no mode, is a usage error', () => {
    const dir = project();
    const bad = run(['config', '--effective', '--section', 'diagram'], dir);
    expect(bad.code).toBe(2);
    expect(bad.stderr).toContain('The sections: page, layout');
    expect(run(['config', '--json-schema', '--section', 'nope'], dir).code).toBe(2);
    expect(run(['config'], dir).code).toBe(2);
    expect(run(['config', '--effective', '--section', 'diagrams.fontFamily'], dir).stderr).toContain('The settings of diagrams: ');
  }, 60_000);
});
