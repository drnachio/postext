import { describe, it, expect } from 'vitest';
import { buildDocument } from '../../pipeline/index.js';
import { renderDiagramFor, diagramFencesOf, diagramSlotsOf, standaloneInputOfResource } from '../../pipeline/resources/diagramStandalone.js';
import { resolveAllConfig } from '../../pipeline/config.js';
import type { PostextConfig, Resource } from '../../types.js';
import type { VDTBlock, VDTDocument } from '../../vdt.js';

// #2033: one diagram drawn by itself, as the book would set it.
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

const WIDE = `flowchart LR
  A[Start] --> B{Signed in?}
  B -- yes --> C[Dashboard]
  B -- no --> D[Login form] --> E[Check password] --> F[Send code] --> G[Verify code] --> C`;

const md = (attrs: string, body = WIDE) => `# Auth

Before.

\`\`\`mermaid {${attrs}}
${body}
\`\`\`

After.
`;

const diagramBlocks = (doc: VDTDocument): VDTBlock[] => doc.pages
  .flatMap((p) => [...p.columns.flatMap((c) => c.blocks), ...(p.floats ?? [])])
  .filter((b) => b.resourceBlock?.kind === 'diagram');

describe('renderDiagramFor (#2033)', () => {
  it('gives the scale, size and problems the laid-out book gives the same diagram', () => {
    const config: PostextConfig = { layout: { layoutType: 'double' } };
    const doc = buildDocument({ markdown: md('#fig:login caption="Signing in"') }, config);
    const block = diagramBlocks(doc)[0]!;
    const laid = block.resourceBlock!.score!.diagram!;
    const book = (doc.contentWarnings ?? []).filter((w) => w.kind === 'diagram').map((w) => (w as { problem: string }).problem).sort();
    const fence = diagramFencesOf(md('#fig:login caption="Signing in"'), config)[0]!;
    const alone = renderDiagramFor(fence, config);
    expect(alone.scale).toBeCloseTo(laid.scale, 6);
    expect(alone.widthPx).toBeCloseTo(block.resourceBlock!.bodyRect.width, 3);
    expect(alone.minTextPx).toBeCloseTo(laid.minTextPx, 6);
    expect(alone.problems.map((p) => p.problem).sort()).toEqual(book);
    expect(alone.problems.some((p) => p.problem === 'scaled')).toBe(true);
  });

  it('fits a tall captioned diagram to the page as the book does, and reports it at its fence', () => {
    const tall = `flowchart TD\n${Array.from({ length: 14 }, (_, i) => `  N${i}[Step number ${i}] --> N${i + 1}[Step number ${i + 1}]`).join('\n')}`;
    const text = `---\ntitle: T\n---\n\n# Steps\n\nA paragraph the figure floats from.\n\n\`\`\`mermaid {#fig:tall caption="Every step" nudge="Gone:1,1"}\n${tall}\n\`\`\`\n\nAfter.\n`;
    const config: PostextConfig = { page: { width: { value: 120, unit: 'mm' }, height: { value: 150, unit: 'mm' } } };
    const doc = buildDocument({ markdown: text }, config);
    const laid = diagramBlocks(doc)[0]!.resourceBlock!.score!.diagram!;
    const fence = diagramFencesOf(text, config)[0]!;
    const alone = renderDiagramFor(fence, config);
    // Taller than the page: scaled under what its width alone would give.
    const own = renderDiagramFor(fence, config, { fit: 'natural' });
    expect(laid.scale).toBeLessThan(Math.min(1, own.slotPx / own.render.drawing.widthPx) - 0.01);
    expect(alone.scale).toBeCloseTo(laid.scale, 6);
    expect(alone.minStrokePx).toBeCloseTo(laid.minStrokePx, 6);
    // The book's warnings name the fence's own line, not the paragraph's.
    const at = (doc.contentWarnings ?? []).find((w) => w.kind === 'diagram' && (w as { problem: string }).problem === 'staleHint') as { sourceStart?: number } | undefined;
    expect(at?.sourceStart).toBeDefined();
    expect(text.slice(at!.sourceStart).startsWith('```mermaid')).toBe(true);
    expect(alone.problems.map((p) => p.problem).sort()).toEqual((doc.contentWarnings ?? []).filter((w) => w.kind === 'diagram').map((w) => (w as { problem: string }).problem).sort());
  });

  it('finds every fence with its id, attributes, caption and the line of its source', () => {
    const text = `---\ntitle: X\n---\n${md('#fig:a caption="A" theme=blueprint size=page nudge="B:1,-0.5" alt="The flow"')}\n\`\`\`dot\ndigraph { a -> b }\n\`\`\`\n`;
    const found = diagramFencesOf(text);
    expect(found.map((f) => f.format)).toEqual(['mermaid', 'dot']);
    const a = found[0]!;
    expect(a.id).toBe('fig:a');
    expect(a.caption).toBe('A');
    expect(a.theme).toBe('blueprint');
    expect(a.span).toBe('page');
    expect(a.nudge).toEqual({ B: { x: 1, y: -0.5 } });
    expect(a.altText).toBe('The flow');
    // The source starts the line after the fence.
    expect(text.split('\n')[a.line - 1]).toBe('flowchart LR');
    expect(found[1]!.id).toMatch(/^diagram-/);
    expect(text.split('\n')[found[1]!.line - 1]).toBe('digraph { a -> b }');
  });

  it('draws for a column, the text block, a share or a length', () => {
    const config: PostextConfig = { layout: { layoutType: 'double' } };
    const { columnPx, pagePx } = diagramSlotsOf(resolveAllConfig(config));
    expect(pagePx).toBeGreaterThan(columnPx * 1.9);
    const input = { source: WIDE, format: 'mermaid' as const };
    const col = renderDiagramFor(input, config);
    const page = renderDiagramFor(input, config, { width: 'page' });
    const half = renderDiagramFor(input, config, { width: 0.5 });
    const len = renderDiagramFor(input, config, { width: { value: 30, unit: 'mm' } });
    expect(col.context).toBe('column');
    expect(col.slotPx).toBeCloseTo(columnPx, 6);
    expect(page.slotPx).toBeCloseTo(pagePx, 6);
    expect(page.scale).toBeGreaterThan(col.scale);
    expect(half.slotPx).toBeCloseTo(columnPx / 2, 6);
    expect(half.context).toBe('share');
    expect(len.context).toBe('length');
    expect(len.slotPx).toBeCloseTo((30 / 25.4) * resolveAllConfig(config).page.dpi, 3);
    // The fence's own size=page, unless the caller asks for another slot.
    expect(renderDiagramFor({ ...input, span: 'page' }, config).context).toBe('page');
    // Kept at its own size: no scale, no `scaled`.
    const natural = renderDiagramFor(input, config, { fit: 'natural' });
    expect(natural.scale).toBe(1);
    expect(natural.problems.some((p) => p.problem === 'scaled')).toBe(false);
  });

  it('applies layout hints, the fence\'s and those tried over them, and reports a stale one', () => {
    const r = renderDiagramFor({ source: WIDE, format: 'mermaid', nudge: { B: { x: 0, y: 2 } } }, undefined, { nudge: { Gone: { x: 1, y: 1 } } });
    expect(r.nudge).toEqual({ B: { x: 0, y: 2 }, Gone: { x: 1, y: 1 } });
    expect(r.problems).toContainEqual({ problem: 'staleHint', name: 'Gone' });
    const plain = renderDiagramFor({ source: WIDE, format: 'mermaid' }, undefined);
    const b = (x: typeof r) => x.render.nodes!.find((n) => n.id === 'B')!;
    expect(b(r).y).toBeGreaterThan(b(plain).y);
  });

  it('reports a diagram that does not draw, with no size checks', () => {
    const r = renderDiagramFor({ source: 'not a diagram', format: 'mermaid' }, undefined);
    expect(r.failed).toBe(true);
    expect(r.widthPx).toBe(0);
    expect(r.problems.map((p) => p.problem)).toEqual(['syntaxError']);
  });

  it('reads a diagram resource as its fence would be read', () => {
    const resource = { id: 'r', kind: 'diagram', typeId: 'figure', altText: 'Alt', placement: { span: 'page', width: 0.5 }, diagram: { format: 'dot', source: 'digraph { a -> b }', theme: 'ink' } } as Resource;
    expect(standaloneInputOfResource(resource)).toEqual({ source: 'digraph { a -> b }', format: 'dot', theme: 'ink', altText: 'Alt', span: 'page', width: 0.5 });
    expect(standaloneInputOfResource({ id: 'x', kind: 'table', typeId: 'table' } as Resource)).toBeUndefined();
  });
});
