import { describe, it, expect } from 'vitest';
import { buildDocument } from '../../pipeline/index.js';
import { renderDiagram } from '../../diagrams/render.js';
import { parseMermaid } from '../../diagrams/mermaid/index.js';
import { DEFAULT_RESOLVED_DIAGRAMS, resolveDiagramsConfig, stripDiagramsDefaults } from '../../defaults/resources/diagrams.js';
import { readNudgeAttr, writeNudgeAttr } from '../../parse/diagramFence.js';
import { renderToHtmlIndexed } from '../../html-backend/html-backend.js';
import { linkTargetAtPixel } from '../../geometry/hitTest.js';
import type { GraphModel } from '../../diagrams/model.js';
import type { VDTBlock, VDTDocument } from '../../vdt.js';
import type { PostextConfig } from '../../types.js';

// #1971 (links, tooltips and steps on screen) and #1972 (boxes moved by
// hand, kept as layout hints).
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

const book = { dpi: 96, bodyFamily: 'serif', bodySizePx: 14, monoFamily: 'monospace', textHex: '#222222', inkHex: '#2f4b7c' };
const draw = (src: string, nudge?: Record<string, { x: number; y: number }>) =>
  renderDiagram(src, 'mermaid', { diagrams: DEFAULT_RESOLVED_DIAGRAMS, book, width: 480, lang: 'en', measure: (t, f) => t.length * f.size * 0.5, ...(nudge ? { nudge } : {}) });
const fence = (body: string, attrs = '') => `# Diagrams\n\nBefore.\n\n\`\`\`mermaid${attrs ? ` {${attrs}}` : ''}\n${body}\n\`\`\`\n\nAfter.\n`;
const allBlocks = (doc: VDTDocument): VDTBlock[] => doc.pages.flatMap((p) => [...p.columns.flatMap((c) => c.blocks), ...(p.floats ?? [])]);
const diagramBlock = (doc: VDTDocument) => allBlocks(doc).find((b) => b.resourceBlock?.kind === 'diagram')!;

const LINKED = `flowchart TD
  A[Docs] --> B[Search]
  B --> C[Report]
  click A "https://example.org/docs" "Open the docs" _blank
  click B href "#sec-search" "Where search is explained"
  click C callback "Runs a script"`;

const SEQ = `sequenceDiagram
  Alice->>Bob: Hello
  Bob-->>Alice: Hi
  Note over Alice,Bob: A note
  Alice->>Bob: Bye`;

describe('diagram links (#1971)', () => {
  it('reads click lines: link, tooltip, target; a callback gives its tooltip alone', () => {
    const m = parseMermaid(LINKED);
    expect(m.ok).toBe(true);
    const nodes = (m.ok ? m.diagram.model : null) as GraphModel;
    const byId = new Map(nodes.nodes.map((n) => [n.id, n]));
    expect(byId.get('A')).toMatchObject({ link: 'https://example.org/docs', tooltip: 'Open the docs', linkTarget: '_blank' });
    expect(byId.get('B')).toMatchObject({ link: '#sec-search', tooltip: 'Where search is explained' });
    expect(byId.get('C')!.link).toBeUndefined();
    expect(byId.get('C')!.tooltip).toBe('Runs a script');
  });

  it('never keeps a script as a link', () => {
    const m = parseMermaid('flowchart TD\n  A --> B\n  click A "javascript:alert(1)" "x"');
    const a = (m.ok ? (m.diagram.model as GraphModel) : null)!.nodes.find((n) => n.id === 'A')!;
    expect(a.link).toBeUndefined();
  });

  it('gives every node of a graph its box, with its link and tooltip', () => {
    const r = draw(LINKED);
    expect(r.nodes?.map((n) => n.id)).toEqual(['A', 'B', 'C']);
    const a = r.nodes!.find((n) => n.id === 'A')!;
    expect(a).toMatchObject({ label: 'Docs', link: 'https://example.org/docs', tooltip: 'Open the docs', target: '_blank' });
    expect(a.w).toBeGreaterThan(0);
    expect(a.x + a.w).toBeLessThanOrEqual(r.drawing.widthPx + 0.01);
    expect(r.em).toBeGreaterThan(0);
  });

  it('makes linked nodes links in the HTML output, the tooltip as the title', () => {
    const doc = buildDocument({ markdown: fence(LINKED) });
    const html = renderToHtmlIndexed(doc).pages.map((p) => p.innerHtml).join('');
    expect(html).toContain('class="pt-diagram-link" href="https://example.org/docs" target="_blank" rel="noopener noreferrer" title="Open the docs" aria-label="Docs"');
    expect(html).toMatch(/class="pt-diagram-link" href="#[^"]*sec-search"[^>]*title="Where search is explained"/);
    // The EPUB opens no window of its own.
    const epub = renderToHtmlIndexed(doc, { output: 'epub' }).pages.map((p) => p.innerHtml).join('');
    expect(epub).toContain('href="https://example.org/docs" rel="noopener noreferrer"');
    expect(epub).not.toContain('target="_blank"');
  });

  it('follows a linked node on the canvas and in the Folio (hit test)', () => {
    const doc = buildDocument({ markdown: fence(LINKED) });
    const b = diagramBlock(doc);
    const rb = b.resourceBlock!;
    const k = rb.bodyRect.width / rb.score!.systems[0]!.width;
    const a = rb.score!.diagram!.nodes!.find((n) => n.id === 'A')!;
    const x = b.bbox.x + rb.bodyRect.x + (a.x + a.w / 2) * k;
    const y = b.bbox.y + rb.bodyRect.y + (a.y + a.h / 2) * k;
    expect(linkTargetAtPixel(doc, b.pageIndex, x, y)).toEqual({ kind: 'url', href: 'https://example.org/docs' });
  });

  it('carries the links of DOT and D2 nodes', () => {
    const opts = { diagrams: DEFAULT_RESOLVED_DIAGRAMS, book, width: 480, lang: 'en', measure: (t: string, f: { size: number }) => t.length * f.size * 0.5 };
    const dot = renderDiagram('digraph { a [URL="https://example.org/a" tooltip="To a"]; a -> b }', 'dot', opts);
    expect(dot.nodes?.find((n) => n.id === 'a')).toMatchObject({ link: 'https://example.org/a', tooltip: 'To a' });
    const d2 = renderDiagram('x: { link: https://example.org/x }\nx -> y', 'd2', opts);
    expect(d2.nodes?.find((n) => n.id === 'x')?.link).toBe('https://example.org/x');
  });

  it('leaves the print drawing as it was', () => {
    const plain = draw('flowchart TD\n  A[Docs] --> B[Search]\n  B --> C[Report]');
    expect(draw(LINKED).drawing.items).toEqual(plain.drawing.items);
  });
});

describe('sequence steps (#1971)', () => {
  it('groups the messages and notes of the SVG in nested steps; the items stay', () => {
    const r = draw(SEQ);
    expect(r.steps).toBe(4);
    const svg = r.drawing.svg;
    expect(svg.match(/<g data-pt-step="\d+">/g)).toHaveLength(4);
    expect(svg.indexOf('data-pt-step="2"')).toBeGreaterThan(svg.indexOf('data-pt-step="1"'));
    expect(svg.match(/<\/g>/g)!.length).toBe(4);
  });

  it('adds step buttons in the HTML output only when asked', () => {
    const off = buildDocument({ markdown: fence(SEQ) });
    expect(diagramBlock(off).resourceBlock!.score!.diagram!.reveal).toBeUndefined();
    expect(renderToHtmlIndexed(off).pages.map((p) => p.innerHtml).join('')).not.toContain('pt-dgs-r');
    const on = buildDocument({ markdown: fence(SEQ) }, { diagrams: { stepReveal: true } } as PostextConfig);
    const html = renderToHtmlIndexed(on).pages.map((p) => p.innerHtml).join('');
    expect(html.match(/class="pt-dgs-r"/g)).toHaveLength(4);
    expect(html).toContain('aria-label="Step 4 of 4" checked');
    expect(html).toContain('[data-pt-step="2"]{visibility:hidden}');
    expect(html).toContain('@media print');
    // The drawing sits under the buttons' strip, so they cover none of it.
    expect(html).toMatch(/class="pt-dgs-d" style="[^"]*top:50px;[^"]*transform:scale\(0\.\d+\)/);
    // Not in the EPUB.
    expect(renderToHtmlIndexed(on, { output: 'epub' }).pages.map((p) => p.innerHtml).join('')).not.toContain('pt-dgs-r');
    // The fence decides for one diagram.
    const none = buildDocument({ markdown: fence(SEQ, 'reveal=none') }, { diagrams: { stepReveal: true } } as PostextConfig);
    expect(diagramBlock(none).resourceBlock!.score!.diagram!.reveal).toBeUndefined();
    const steps = buildDocument({ markdown: fence(SEQ, 'reveal=steps') });
    expect(diagramBlock(steps).resourceBlock!.score!.diagram!.reveal).toBe(true);
  });

  it('resolves and strips stepReveal', () => {
    expect(resolveDiagramsConfig({ stepReveal: true }, undefined).stepReveal).toBe(true);
    expect(DEFAULT_RESOLVED_DIAGRAMS.stepReveal).toBe(false);
    expect(stripDiagramsDefaults({ stepReveal: false })).toBeUndefined();
  });
});

describe('layout hints (#1972)', () => {
  const FLOW = 'flowchart TD\n  A[Start] --> B[Middle]\n  B --> C[End]';

  it('moves a node by its hint, in em of the node labels', () => {
    const base = draw(FLOW);
    const moved = draw(FLOW, { B: { x: 3, y: 1 } });
    const em = base.em!;
    const at = (r: typeof base, id: string) => r.nodes!.find((n) => n.id === id)!;
    // Relative to A, which stays where the layout put it.
    const dx = (at(moved, 'B').x - at(moved, 'A').x) - (at(base, 'B').x - at(base, 'A').x);
    const dy = (at(moved, 'B').y - at(moved, 'A').y) - (at(base, 'B').y - at(base, 'A').y);
    expect(dx).toBeCloseTo(3 * em, 0);
    expect(dy).toBeCloseTo(1 * em, 0);
    expect(moved.warnings.filter((w) => w.kind === 'diagramStaleHint')).toHaveLength(0);
  });

  it('turns a hint the right way in a sideways diagram', () => {
    const lr = 'flowchart LR\n  A[Start] --> B[Middle]\n  B --> C[End]';
    const base = draw(lr);
    const moved = draw(lr, { B: { x: 0, y: 2 } });
    const at = (r: typeof base, id: string) => r.nodes!.find((n) => n.id === id)!;
    const dy = (at(moved, 'B').y - at(moved, 'A').y) - (at(base, 'B').y - at(base, 'A').y);
    const dx = (at(moved, 'B').x - at(moved, 'A').x) - (at(base, 'B').x - at(base, 'A').x);
    expect(dy).toBeCloseTo(2 * base.em!, 0);
    expect(dx).toBeCloseTo(0, 0);
  });

  it('drops a hint whose node is gone, with a staleHint warning', () => {
    const r = draw(FLOW, { B: { x: 1, y: 0 }, Gone: { x: 2, y: 2 } });
    expect(r.warnings).toContainEqual({ kind: 'diagramStaleHint', name: 'Gone' });
    const doc = buildDocument({ markdown: fence(FLOW, 'nudge="B:1,0 Gone:2,2"') });
    const problems = (doc.contentWarnings ?? []).filter((x) => x.kind === 'diagram') as Array<{ problem: string; name?: string }>;
    expect(problems).toContainEqual(expect.objectContaining({ problem: 'staleHint', name: 'Gone' }));
  });

  it('keeps a hint across an edit that keeps the node id', () => {
    const before = buildDocument({ markdown: fence(FLOW, 'nudge="B:2,0"') });
    const after = buildDocument({ markdown: fence(`${FLOW}\n  C --> D[Archive]`, 'nudge="B:2,0"') });
    const shift = (doc: VDTDocument) => {
      const n = diagramBlock(doc).resourceBlock!.score!.diagram!.nodes!;
      return n.find((x) => x.id === 'B')!.x - n.find((x) => x.id === 'A')!.x;
    };
    const plain = buildDocument({ markdown: fence(FLOW) });
    expect(shift(before)).toBeGreaterThan(shift(plain) + 1);
    expect(shift(after)).toBeCloseTo(shift(before), 0);
    expect((after.contentWarnings ?? []).some((w) => w.kind === 'diagram' && (w as { problem: string }).problem === 'staleHint')).toBe(false);
  });

  it('reads and writes the nudge attribute', () => {
    expect(readNudgeAttr('A:1.5,-0.5 B:0,2;bad c:x,1')).toEqual({ A: { x: 1.5, y: -0.5 }, B: { x: 0, y: 2 } });
    expect(readNudgeAttr('')).toBeUndefined();
    expect(writeNudgeAttr({ A: { x: 1.504, y: -0.5 }, B: { x: 0, y: 0 }, 'node.1': { x: 2, y: 0 } })).toBe('A:1.5,-0.5 node.1:2,0');
    expect(readNudgeAttr(writeNudgeAttr({ X: { x: -3, y: 4.25 } }))).toEqual({ X: { x: -3, y: 4.25 } });
  });

  it('takes a resource diagram\'s nudge too', () => {
    const doc = buildDocument({
      markdown: '# R\n\n::resource{id="d1"}\n\nAfter.\n',
      resources: [{ id: 'd1', kind: 'diagram', typeId: 'figure', diagram: { format: 'mermaid', source: FLOW, nudge: { C: { x: 4, y: 0 } } } } as never],
    });
    const nodes = diagramBlock(doc).resourceBlock!.score!.diagram!.nodes!;
    const plain = draw(FLOW).nodes!;
    const shift = (n: typeof nodes) => n.find((x) => x.id === 'C')!.x - n.find((x) => x.id === 'A')!.x;
    expect(shift(nodes)).toBeGreaterThan(shift(plain) + 10);
  });
});
