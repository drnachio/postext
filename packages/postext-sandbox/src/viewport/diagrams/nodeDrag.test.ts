import { describe, expect, it } from 'vitest';
import { buildDocument, readNudgeAttr, type Resource } from 'postext';
import type { ComposedBook } from '../../book/types.js';
import { diagramNodeAt, diagramNodesOnPage, fenceHintsEdit, fenceLineWithHints, hintsAfterMove, resourceWithHints } from './nodeDrag.js';

// #1972: a diagram's boxes moved by hand, written as layout hints.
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

const FLOW = 'flowchart TD\n  A[Start] --> B[Middle]\n  B --> C[End]';
const chapter = (attrs: string) => `# Diagrams\n\nBefore.\n\n\`\`\`mermaid${attrs}\n${FLOW}\n\`\`\`\n\nAfter.\n`;
const bookOf = (markdown: string): ComposedBook => ({
  markdown, metadata: {}, scope: 'book',
  segments: [{ chapterId: 'c1', index: 0, start: 0, end: markdown.length, lineStart: 0, lineCount: markdown.split('\n').length }],
} as unknown as ComposedBook);

describe('diagram node drag (#1972)', () => {
  const doc = buildDocument({ markdown: chapter(' {#flow nudge="B:1,0 Gone:3,3"}') });
  const nodes = diagramNodesOnPage(doc, 0);

  it('finds the nodes of a diagram on its page, in sheet px', () => {
    expect(nodes.map((n) => n.node.id)).toEqual(['A', 'B', 'C']);
    const b = nodes[1]!;
    expect(b.resourceId).toBe('flow');
    expect(b.emPx).toBeGreaterThan(0);
    expect(diagramNodeAt(nodes, b.x + b.width / 2, b.y + b.height / 2)?.node.id).toBe('B');
    expect(diagramNodeAt(nodes, -10, -10)).toBeNull();
  });

  it('adds a move to the node\'s hint and drops the hints of gone nodes', () => {
    const b = nodes[1]!;
    expect(hintsAfterMove(b, b.emPx * 2, -b.emPx)).toEqual({ B: { x: 3, y: -1 } });
    // Put back: no hint left.
    expect(hintsAfterMove(b, 0, 0, true)).toEqual({});
    const c = nodes[2]!;
    expect(hintsAfterMove(c, c.emPx, 0)).toEqual({ B: { x: 1, y: 0 }, C: { x: 1, y: 0 } });
  });

  it('writes the hint in the fence\'s attributes', () => {
    expect(fenceLineWithHints('```mermaid', { A: { x: 1, y: 2 } })).toBe('```mermaid {nudge="A:1,2"}');
    expect(fenceLineWithHints('```mermaid {#f caption="X"}', { A: { x: 1, y: 2 } })).toBe('```mermaid {#f caption="X" nudge="A:1,2"}');
    expect(fenceLineWithHints('```mermaid {#f nudge="A:1,2" theme=ink}', { B: { x: -1, y: 0 } })).toBe('```mermaid {#f nudge="B:-1,0" theme=ink}');
    expect(fenceLineWithHints('```mermaid {nudge="A:1,2"}', {})).toBe('```mermaid');
    expect(fenceLineWithHints('```mermaid caption="X"', { A: { x: 1, y: 0 } })).toBe('```mermaid caption="X" nudge="A:1,0"');
  });

  it('finds the fence of a diagram in the book and edits its line', () => {
    const md = chapter(' {#flow nudge="B:1,0"}');
    const edit = fenceHintsEdit(bookOf(md), 'flow', { B: { x: 2, y: 0.5 } });
    expect(edit?.chapterId).toBe('c1');
    const change = edit!.changes[0]!;
    const next = md.slice(0, change.from) + change.insert + md.slice(change.to);
    expect(next).toContain('```mermaid {#flow nudge="B:2,0.5"}\nflowchart TD');
    const again = buildDocument({ markdown: next });
    const rb = again.pages.flatMap((p) => p.columns.flatMap((c) => c.blocks)).find((b) => b.resourceBlock?.kind === 'diagram')!.resourceBlock!;
    expect(rb.resource.diagram?.nudge).toEqual(readNudgeAttr('B:2,0.5'));
    // A fence without an id is found by the id made from its source.
    const plain = chapter('');
    const pdoc = buildDocument({ markdown: plain });
    const id = diagramNodesOnPage(pdoc, 0)[0]!.resourceId;
    expect(fenceHintsEdit(bookOf(plain), id, { A: { x: 1, y: 1 } })?.changes[0]?.insert).toBe('```mermaid {nudge="A:1,1"}');
  });

  it('writes the hint on a resource diagram', () => {
    const r = { id: 'd', kind: 'diagram', typeId: 'figure', diagram: { format: 'mermaid', source: FLOW, nudge: { A: { x: 1, y: 0 } } } } as unknown as Resource;
    expect(resourceWithHints(r, { A: { x: 1, y: 0 } })).toBeNull();
    expect(resourceWithHints(r, { B: { x: 2, y: 0 } }, 5)?.diagram).toEqual({ format: 'mermaid', source: FLOW, nudge: { B: { x: 2, y: 0 } } });
    expect(resourceWithHints(r, {}, 5)?.diagram).toEqual({ format: 'mermaid', source: FLOW });
  });
});
