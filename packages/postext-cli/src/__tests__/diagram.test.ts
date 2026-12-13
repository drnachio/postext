// postext diagram (#2033), end to end from the sources: one diagram drawn
// in the book's design, cropped, with its check JSON in the schema of
// `postext check`'s diagram warnings.
import { describe, expect, it } from 'bun:test';
import { existsSync, mkdtempSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';

const MAIN = resolve(import.meta.dir, '..', 'main.ts');
const POSTEXT_PDF = resolve(import.meta.dir, '..', '..', '..', 'postext-pdf');
const cmd = process.env.POSTEXT_BIN ? [resolve(process.env.POSTEXT_BIN)] : [process.execPath, MAIN];
const SCHEMA = JSON.parse(readFileSync(resolve(import.meta.dir, '..', '..', '..', '..', 'apps', 'web', 'public', 'schemas', 'postext-diagram.schema.json'), 'utf8')) as Schema;

function run(args: string[], cwd: string, stdin?: string) {
  const r = Bun.spawnSync([...cmd, ...args, '--offline'], { cwd, env: { ...process.env, NO_COLOR: '1', SOURCE_DATE_EPOCH: '1700000000', POSTEXT_CACHE_DIR: join(cwd, '.cache') }, ...(stdin !== undefined ? { stdin: Buffer.from(stdin) } : {}) });
  return { code: r.exitCode, stdout: r.stdout.toString(), stderr: r.stderr.toString() };
}

const WIDE = `flowchart LR
  A[Start] --> B{Signed in?}
  B -- yes --> C[Dashboard]
  B -- no --> D[Login form] --> E[Check password] --> F[Send code] --> G[Verify code] --> C
`;
const TALL = WIDE.replace('flowchart LR', 'flowchart TD');

function project(): string {
  const dir = mkdtempSync(join(tmpdir(), 'postext-diagram-'));
  writeFileSync(join(dir, 'wide.mmd'), WIDE);
  writeFileSync(join(dir, 'tall.mmd'), TALL);
  writeFileSync(join(dir, 'graph.gv'), 'digraph { a -> b; b -> c }\n');
  writeFileSync(join(dir, 'bad.mmd'), 'not a diagram\n');
  writeFileSync(join(dir, 'ch.md'), `# Auth\n\nBefore.\n\n\`\`\`mermaid {#fig:login caption="Signing in"}\n${WIDE}\`\`\`\n\nBetween.\n\n\`\`\`dot\ndigraph {\n  a -> b\n  b -> c [color=red]\n}\n\`\`\`\n`);
  return dir;
}

type Entry = Record<string, unknown> & { id: string; scale: number; warnings: Array<Record<string, unknown> & { problem: string; at?: string }> };
const entries = (stdout: string): Entry[] => (JSON.parse(stdout) as { diagrams: Entry[] }).diagrams;

interface Schema { type?: string; enum?: unknown[]; const?: unknown; required?: string[]; properties?: Record<string, Schema>; additionalProperties?: boolean | Schema; items?: Schema; $ref?: string; pattern?: string }
/** The part of JSON Schema the entry's schema uses. */
function validate(value: unknown, schema: Schema, path = '$'): string[] {
  const s = schema.$ref ? (SCHEMA as unknown as { $defs: Record<string, Schema> }).$defs[schema.$ref.split('/').pop()!]! : schema;
  if (s.enum && !s.enum.includes(value)) return [`${path}: ${JSON.stringify(value)} not in enum`];
  if (s.const !== undefined && value !== s.const) return [`${path}: not ${JSON.stringify(s.const)}`];
  if (s.type === 'string' && typeof value !== 'string') return [`${path}: not a string`];
  if (s.type === 'string' && s.pattern && !new RegExp(s.pattern).test(value as string)) return [`${path}: does not match ${s.pattern}`];
  if (s.type === 'number' && typeof value !== 'number') return [`${path}: not a number`];
  if (s.type === 'boolean' && typeof value !== 'boolean') return [`${path}: not a boolean`];
  if (s.type === 'array') return Array.isArray(value) ? value.flatMap((v, i) => validate(v, s.items ?? {}, `${path}[${i}]`)) : [`${path}: not an array`];
  if (s.type === 'object' || s.properties) {
    if (typeof value !== 'object' || value === null) return [`${path}: not an object`];
    const o = value as Record<string, unknown>;
    const out = (s.required ?? []).filter((k) => !(k in o)).map((k) => `${path}.${k}: missing`);
    for (const [k, v] of Object.entries(o)) {
      const p = s.properties?.[k];
      if (p) out.push(...validate(v, p, `${path}.${k}`));
      else if (s.additionalProperties === false) out.push(`${path}.${k}: not allowed`);
      else if (typeof s.additionalProperties === 'object') out.push(...validate(v, s.additionalProperties, `${path}.${k}`));
    }
    return out;
  }
  return [];
}

describe('postext diagram (#2033)', () => {
  it('draws a diagram file cropped to the drawing, with a check JSON that meets its schema', () => {
    const dir = project();
    const r = run(['diagram', 'wide.mmd', '-o', 'wide.svg', '--json'], dir);
    expect(r.code).toBe(0);
    const [e] = entries(r.stdout);
    expect(validate(e, SCHEMA)).toEqual([]);
    expect(e!.id).toBe('wide');
    expect(e!.format).toBe('mermaid');
    expect(e!.kind).toBe('flowchart');
    expect(e!.scale).toBeLessThan(1);
    expect(e!.warnings.map((w) => w.problem)).toContain('scaled');
    expect((e!.nodes as unknown[]).length).toBe(7);
    const svg = readFileSync(join(dir, 'wide.svg'), 'utf8');
    // The canvas is the drawing as set, in mm, and its words in the book's faces.
    const printed = e!.printedMm as { width: number; height: number };
    expect(Number(/width="([\d.]+)mm"/.exec(svg)![1])).toBeCloseTo(printed.width, 0);
    expect(svg).toContain('<title>');
    expect(svg).toContain('@font-face');
    expect(svg).not.toContain('currentColor');
    // Every warning also goes to the top-level list, with its fields.
    const top = (JSON.parse(r.stdout) as { warnings: Array<{ kind: string; data: Record<string, unknown> }> }).warnings.filter((w) => w.kind === 'diagram');
    expect(top.map((w) => w.data.problem)).toEqual(e!.warnings.map((w) => w.problem));
    expect(top[0]!.data.resourceId).toBe('wide');
  }, 60_000);

  it('reads the language from the extension or --lang, and stdin', () => {
    const dir = project();
    const gv = entries(run(['diagram', 'graph.gv', '--check-only', '--json'], dir).stdout)[0]!;
    expect(gv.format).toBe('dot');
    const piped = run(['diagram', '-', '--lang', 'dot', '-o', '-'], dir, 'digraph { x -> y }\n');
    expect(piped.code).toBe(0);
    expect(piped.stdout.startsWith('<svg')).toBe(true);
    expect(run(['diagram', 'graph.gv', '--lang', 'klingon', '--check-only'], dir).code).toBe(2);
  }, 60_000);

  it('picks a block of a Markdown file by id, by index or all of them, at the line it is written', () => {
    const dir = project();
    const byId = entries(run(['diagram', 'ch.md#fig:login', '--check-only', '--json'], dir).stdout);
    expect(byId.map((e) => e.id)).toEqual(['fig:login']);
    expect(byId[0]!.source).toBe('ch.md:6');
    expect(entries(run(['diagram', 'ch.md', '--id', 'login', '--check-only', '--json'], dir).stdout)[0]!.id).toBe('fig:login');
    const second = entries(run(['diagram', 'ch.md', '--index', '2', '--check-only', '--json'], dir).stdout)[0]!;
    expect(second.format).toBe('dot');
    // The colour the DOT source sets is left out: reported at the fence,
    // as postext check reports it.
    expect(second.warnings.find((w) => w.problem === 'styleIgnored')?.at).toBe('ch.md:14');
    expect(entries(run(['diagram', 'ch.md', '--all', '--check-only', '--json'], dir).stdout)).toHaveLength(2);
    const unknown = run(['diagram', 'ch.md', '--id', 'nope', '--check-only'], dir);
    expect(unknown.code).toBe(2);
    expect(unknown.stderr).toContain('fig:login');
    // Two diagrams and none picked: a usage error that names them.
    expect(run(['diagram', 'ch.md', '--check-only'], dir).code).toBe(2);
  }, 60_000);

  it('reports what postext check reports for the same diagram, with the same fields', () => {
    const dir = project();
    const check = JSON.parse(run(['check', 'ch.md', '--json'], dir).stdout) as { warnings: Array<{ kind: string; at?: string; data?: Record<string, unknown> }> };
    const fromCheck = check.warnings.filter((w) => w.kind === 'diagram').map((w) => ({ at: w.at, ...w.data })).sort((a, b) => JSON.stringify(a).localeCompare(JSON.stringify(b)));
    const alone = JSON.parse(run(['diagram', 'ch.md', '--all', '--check-only', '--json'], dir).stdout) as { warnings: Array<{ kind: string; at?: string; data?: Record<string, unknown> }> };
    const fromDiagram = alone.warnings.filter((w) => w.kind === 'diagram').map((w) => ({ at: w.at, ...w.data })).sort((a, b) => JSON.stringify(a).localeCompare(JSON.stringify(b)));
    expect(fromCheck.length).toBeGreaterThan(0);
    expect(fromDiagram).toEqual(fromCheck);
  }, 60_000);

  it('draws for a column, the text block, a share or a length, and at its own size with --fit natural', () => {
    const dir = project();
    const at = (...args: string[]) => entries(run(['diagram', 'wide.mmd', '--check-only', '--json', ...args], dir).stdout)[0]! as Entry & { width: { context: string; columnMm: number; slotMm: number } };
    const col = at();
    const page = at('--width', 'page');
    const share = at('--width', '50%');
    const len = at('--width', '30mm');
    expect(page.scale).toBeGreaterThan(col.scale);
    expect(share.width.slotMm).toBeCloseTo(col.width.columnMm / 2, 0);
    expect(len.width.slotMm).toBeCloseTo(30, 1);
    expect(len.width.context).toBe('length');
    expect(at('--fit', 'natural').scale).toBe(1);
    // The design's settings: a single column is wider than one of two.
    expect(at('--set', 'layout.layoutType=single').width.columnMm).toBeGreaterThan(col.width.columnMm);
  }, 60_000);

  it('writes a PDF of one page and pictures at the dpi asked, padded', async () => {
    const dir = project();
    expect(run(['diagram', 'tall.mmd', '-o', 'tall.pdf', '--pad', '2mm', '-q'], dir).code).toBe(0);
    const { PDFDocument } = await import(Bun.resolveSync('pdf-lib', POSTEXT_PDF)) as { PDFDocument: { load(bytes: Uint8Array): Promise<{ getPageCount(): number; getPage(i: number): { getWidth(): number } }> } };
    const pdf = await PDFDocument.load(readFileSync(join(dir, 'tall.pdf')));
    expect(pdf.getPageCount()).toBe(1);
    const e = entries(run(['diagram', 'tall.mmd', '-o', 'tall.png', '--dpi', '100', '--pad', '2mm', '--background', 'paper', '--json'], dir).stdout)[0]! as Entry & { printedMm: { width: number; height: number } };
    // The page is the drawing plus the padding.
    const [w] = [pdf.getPage(0).getWidth()];
    expect((w / 72) * 25.4).toBeCloseTo(e.printedMm.width + 4, 0);
    const png = readFileSync(join(dir, 'tall.png'));
    const width = png.readUInt32BE(16);
    // printedMm is rounded to a tenth of a mm: a pixel either way.
    expect(Math.abs(width - ((e.printedMm.width + 4) / 25.4) * 100)).toBeLessThanOrEqual(1);
  }, 60_000);

  it('gives the same bytes on every run', () => {
    const dir = project();
    for (const ext of ['svg', 'pdf', 'png']) {
      run(['diagram', 'tall.mmd', '-o', `a.${ext}`, '-q'], dir);
      run(['diagram', 'tall.mmd', '-o', `b.${ext}`, '-q'], dir);
      expect(readFileSync(join(dir, `a.${ext}`)).equals(readFileSync(join(dir, `b.${ext}`)))).toBe(true);
    }
  }, 60_000);

  it('exits 3 for a diagram that does not draw, with --strict and with --fail-on', () => {
    const dir = project();
    const bad = run(['diagram', 'bad.mmd', '-o', 'bad.svg', '--json'], dir);
    expect(bad.code).toBe(3);
    // The grey box is written all the same.
    expect(existsSync(join(dir, 'bad.svg'))).toBe(true);
    expect(entries(bad.stdout)[0]!.failed).toBe(true);
    expect(run(['diagram', 'tall.mmd', '--check-only'], dir).code).toBe(0);
    expect(run(['diagram', 'wide.mmd', '--check-only', '--strict'], dir).code).toBe(3);
    expect(run(['diagram', 'wide.mmd', '--check-only', '--fail-on', 'staleHint'], dir).code).toBe(0);
    expect(run(['diagram', 'wide.mmd', '--check-only', '--fail-on', 'scaled'], dir).code).toBe(3);
    expect(run(['diagram', 'wide.mmd', '--check-only', '--fail-on', 'nonsense'], dir).code).toBe(2);
  }, 60_000);

  it('tries layout hints without writing them, and reports one for a node that is gone', () => {
    const dir = project();
    const before = readFileSync(join(dir, 'ch.md'), 'utf8');
    const e = entries(run(['diagram', 'ch.md#fig:login', '--check-only', '--json', '--nudge', 'B:0,2', '--nudge', 'Gone:1,1'], dir).stdout)[0]!;
    expect(e.nudge).toEqual({ B: { x: 0, y: 2 }, Gone: { x: 1, y: 1 } });
    expect(e.warnings.some((w) => w.problem === 'staleHint' && w.name === 'Gone')).toBe(true);
    expect(readFileSync(join(dir, 'ch.md'), 'utf8')).toBe(before);
  }, 60_000);

  it('writes every diagram into a folder, named by --pattern, and nothing with --check-only', () => {
    const dir = project();
    const r = run(['diagram', 'ch.md', 'tall.mmd', '--all', '-o', 'out', '--pattern', '{n}-{id}.{ext}', '--svg-fonts', 'none', '--json'], dir);
    expect(r.code).toBe(0);
    expect(readdirSync(join(dir, 'out')).sort()).toEqual(['1-tall.svg', '2-fig-login.svg', expect.stringMatching(/^3-diagram-[0-9a-z]+\.svg$/)]);
    const digests = entries(r.stdout).map((e) => e.digest as string);
    expect(new Set(digests).size).toBe(3);
    expect(readFileSync(join(dir, 'out', '1-tall.svg'), 'utf8')).not.toContain('@font-face');
    run(['diagram', 'tall.mmd', '--check-only', '-o', 'never.svg'], dir);
    expect(existsSync(join(dir, 'never.svg'))).toBe(false);
  }, 60_000);
});
