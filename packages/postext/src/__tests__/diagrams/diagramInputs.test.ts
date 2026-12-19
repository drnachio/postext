import { describe, it, expect } from 'vitest';
import { buildDocument } from '../../pipeline/index.js';
import { migrateConfig, pinLegacyDiagramInputs, CONFIG_VERSION } from '../../bundle/configVersion.js';
import { renderDiagram } from '../../diagrams/render.js';
import { DEFAULT_RESOLVED_DIAGRAMS } from '../../defaults/resources/diagrams.js';
import type { VDTBlock, VDTDocument } from '../../vdt.js';
import type { PostextConfig } from '../../types.js';

// #1969: the new Mermaid types and the DOT, D2 and PlantUML fences, built.
class StubCtx {
  font = '';
  measureText(s: string): { width: number } {
    return { width: s.length * 7 };
  }
}
(globalThis as unknown as { OffscreenCanvas: unknown }).OffscreenCanvas = class {
  getContext(): StubCtx {
    return new StubCtx();
  }
};

const fence = (lang: string, body: string, attrs = '') => `# Diagrams\n\nBefore.\n\n\`\`\`${lang}${attrs ? ` {${attrs}}` : ''}\n${body}\n\`\`\`\n\nAfter.\n`;
const allBlocks = (doc: VDTDocument): VDTBlock[] => doc.pages.flatMap((p) => [...p.columns.flatMap((c) => c.blocks), ...(p.floats ?? [])]);
const drawn = (doc: VDTDocument) => allBlocks(doc).filter((b) => b.resourceBlock?.kind === 'diagram').map((b) => b.resourceBlock!);
const words = (doc: VDTDocument) => drawn(doc).flatMap((rb) => rb.score!.systems.flatMap((s) => s.system.items.filter((it) => it.type === 'text').map((it) => (it as { text: string }).text)));

const book = { dpi: 96, bodyFamily: 'serif', bodySizePx: 14, monoFamily: 'monospace', textHex: '#222222', inkHex: '#2f4b7c' };
const draw = (src: string, format: 'mermaid' | 'dot' | 'd2' | 'plantuml' = 'mermaid', width = 480) =>
  renderDiagram(src, format, { diagrams: DEFAULT_RESOLVED_DIAGRAMS, book, width, lang: 'en', measure: (t, f) => t.length * f.size * 0.5 });

describe('new Mermaid types draw (#1969)', () => {
  const cases: Array<[string, string, string[]]> = [
    ['gantt', 'gantt\n  dateFormat YYYY-MM-DD\n  section Write\n    Draft :d, 2026-01-05, 5d\n    Edit :after d, 3d', ['Write', 'Draft', 'Edit']],
    ['timeline', 'timeline\n  title Print\n  1450 : Press\n  1501 : Italic', ['Print', '1450', 'Press', 'Italic']],
    ['mindmap', 'mindmap\n  root((Book))\n    Fonts\n      Serif\n    Layout', ['Book', 'Fonts', 'Serif', 'Layout']],
    ['gitgraph', 'gitGraph\n  commit id: "one"\n  branch dev\n  commit id: "two"\n  checkout main\n  merge dev', ['main', 'dev', 'one', 'two']],
    ['journey', 'journey\n  title Day\n  section Morning\n    Tea: 5: Me', ['Day', 'Morning', 'Tea', 'Me']],
  ];
  for (const [kind, src, expected] of cases) {
    it(`${kind}: a drawing with its words, alt text made`, () => {
      const r = draw(src);
      expect(r.failed).toBeFalsy();
      expect(r.kind).toBe(kind);
      expect(r.warnings).toEqual([]);
      const texts = r.drawing.items.filter((it) => it.type === 'text').map((it) => (it as { text: string }).text);
      for (const w of expected) expect(texts).toContain(w);
      expect(r.drawing.widthPx).toBeGreaterThan(40);
      expect(r.drawing.heightPx).toBeGreaterThan(20);
      expect(r.alt.length).toBeGreaterThan(5);
    });
  }

  it('gantt: dated axis labels in the book language', () => {
    const src = 'gantt\n  dateFormat YYYY-MM-DD\n  A :2026-01-05, 60d';
    const en = renderDiagram(src, 'mermaid', { diagrams: DEFAULT_RESOLVED_DIAGRAMS, book, width: 480, lang: 'en', measure: (t, f) => t.length * f.size * 0.5 });
    const es = renderDiagram(src, 'mermaid', { diagrams: DEFAULT_RESOLVED_DIAGRAMS, book, width: 480, lang: 'es', measure: (t, f) => t.length * f.size * 0.5 });
    const text = (r: typeof en) => r.drawing.items.filter((it) => it.type === 'text').map((it) => (it as { text: string }).text).join(' ');
    expect(text(en)).toMatch(/Feb|Jan/);
    expect(text(es)).toMatch(/feb|ene/);
  });

  it('timeline stands down the page when its periods do not fit across', () => {
    const many = `timeline\n${Array.from({ length: 12 }, (_, i) => `  ${1900 + i * 10} : Event ${i}`).join('\n')}`;
    const r = draw(many, 'mermaid', 300);
    expect(r.drawing.widthPx).toBeLessThanOrEqual(300);
    expect(r.drawing.heightPx).toBeGreaterThan(r.drawing.widthPx);
  });

  it('gitGraph top to bottom lays lanes across and commits down', () => {
    const r = draw('gitGraph TB:\n  commit\n  commit\n  commit\n  commit');
    expect(r.drawing.heightPx).toBeGreaterThan(r.drawing.widthPx);
  });

  it('mindmap: an icon is reported, not drawn', () => {
    const r = draw('mindmap\n  root\n    A\n    ::icon(fa fa-book)');
    expect(r.warnings).toContainEqual({ kind: 'diagramStyleIgnored', name: '::icon(fa fa-book)' });
  });
});

describe('DOT, D2 and PlantUML fences (#1969)', () => {
  it('draws a ```dot, ```d2 and ```plantuml fence', () => {
    const md = [
      fence('dot', 'digraph { Draft -> Review }'),
      fence('graphviz', 'graph { Left -- Right }'),
      fence('d2', 'Writer -> Press: text'),
      fence('plantuml', '@startuml\nAlice -> Bob : hello\n@enduml'),
      fence('puml', '@startuml\nclass Book\n@enduml'),
    ].join('\n');
    const doc = buildDocument({ markdown: md });
    const rbs = drawn(doc);
    expect(rbs.map((rb) => rb.resource.diagram!.format)).toEqual(['dot', 'dot', 'd2', 'plantuml', 'plantuml']);
    expect(rbs.map((rb) => rb.score?.diagram?.type)).toEqual(['flowchart', 'flowchart', 'flowchart', 'sequence', 'class']);
    const w = words(doc);
    for (const x of ['Draft', 'Review', 'Left', 'Writer', 'text', 'Alice', 'hello', 'Book']) expect(w).toContain(x);
  });

  it('diagrams.inputs keeps a language left out as a code listing', () => {
    const doc = buildDocument({ markdown: fence('dot', 'digraph { A -> B }') + fence('mermaid', 'flowchart LR\n  C --> D') }, { diagrams: { inputs: ['mermaid'] } });
    expect(drawn(doc).map((rb) => rb.resource.diagram!.format)).toEqual(['mermaid']);
    expect(allBlocks(doc).some((b) => JSON.stringify(b).includes('A -> B'))).toBe(true);
  });

  it('names the language in its warnings', () => {
    const doc = buildDocument({ markdown: fence('dot', 'digraph {\n  a -> b\n  {rank=same; a b}\n}') });
    const w = (doc.contentWarnings ?? []).filter((x) => x.kind === 'diagram') as Array<{ problem: string; format?: string; line?: number; text?: string }>;
    expect(w.find((x) => x.problem === 'syntaxError')).toMatchObject({ format: 'dot', line: 3, text: 'rank=same' });
    const pu = buildDocument({ markdown: fence('plantuml', '@startuml\nstart\n:step;\nstop\n@enduml') });
    const u = (pu.contentWarnings ?? []).filter((x) => x.kind === 'diagram') as Array<{ problem: string; format?: string; name?: string }>;
    expect(u[0]).toMatchObject({ problem: 'typeUnsupported', format: 'plantuml', name: 'activity' });
  });

  it('reports a source look (fontname, skinparam) the book sets', () => {
    const r = draw('digraph { fontname="Arial"; a -> b }', 'dot');
    expect(r.warnings).toContainEqual({ kind: 'diagramStyleIgnored', name: 'fontname' });
  });
});

describe('pinLegacyDiagramInputs (#1969)', () => {
  it('reads DOT, D2 and PlantUML fences of a book stored under 25 as code', () => {
    expect(CONFIG_VERSION).toBe(29);
    const content = 'Text\n\n```dot\ndigraph { a -> b }\n```\n';
    const base: PostextConfig = {};
    // It keeps the strokes of its Mermaid diagrams too (rules 28, #2429).
    expect(migrateConfig(base, 24, { content }).diagrams).toEqual({ inputs: ['mermaid'], print: { thickenStrokes: false } });
    expect(migrateConfig(base, 24, { content: 'No fences here.' }).diagrams).toBeUndefined();
    expect(migrateConfig(base, 25, { content }).diagrams).toEqual({ print: { thickenStrokes: false } });
    const own = { diagrams: { inputs: ['dot' as const] } };
    expect(pinLegacyDiagramInputs(own)).toBe(own);
  });
});
