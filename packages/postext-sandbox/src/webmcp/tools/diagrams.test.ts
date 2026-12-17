import { describe, expect, it } from 'vitest';
import { chapter, harness, state } from './testHarness.js';

/** The JSON part of an answer with pictures, or the error. */
const about = (r: { content?: { text: string }[]; error?: string }) => (r.content ? JSON.parse(r.content[0]!.text) : r);

const FLOW = '```mermaid {#fig:flow caption="The flow"}\nflowchart TD\n  A[Start] --> B[End]\n```\n';

describe('sandbox_render_diagram', () => {
  it('reports a fence of the book as postext diagram --json does', async () => {
    const s = state();
    const { call: raw } = harness({ chapters: [chapter('a', 'One', `# One\n\nText.\n\n${FLOW}`), s.chapters[1]!] });
    const call = async (n: string, a: Record<string, unknown>) => about(await raw(n, a));
    const r = await call('sandbox_render_diagram', { id: 'fig:flow', image: false });
    expect(r).toMatchObject({ id: 'fig:flow', format: 'mermaid', kind: 'flowchart', caption: 'The flow', failed: false, source: 'chapter 1, line 6' });
    expect(r.width.context).toBe('column');
    expect(r.scale).toBeGreaterThan(0);
    expect(r.printedMm.width).toBeGreaterThan(0);
    expect(r.nodes.map((n: { id: string }) => n.id).sort()).toEqual(['A', 'B']);
    expect((await call('sandbox_render_diagram', { id: 'nope', image: false })).error).toMatch(/No diagram with id "nope"\. The diagrams: fig:flow\./);
  });

  it('draws code passed to it, and says what fails', async () => {
    const { call: raw } = harness();
    const call = async (n: string, a: Record<string, unknown>) => about(await raw(n, a));
    const r = await call('sandbox_render_diagram', { source: 'digraph { a -> b }', format: 'dot', width: 'page', image: false });
    expect(r).toMatchObject({ format: 'dot', failed: false, width: { context: 'page' } });
    const bad = await call('sandbox_render_diagram', { source: 'flowchart TD\n  A --> ', image: false });
    expect(bad.warnings.length).toBeGreaterThan(0);
    expect((await call('sandbox_render_diagram', { source: 'x', width: 'wide', image: false })).error).toMatch(/width "wide"/);
  });

  it('returns resolved SVG markup without rasterising when output is "svg", without stale tool names', async () => {
    const { call, tools } = harness();
    const desc = tools.get('sandbox_render_diagram')!.description;
    expect(desc).not.toContain('sandbox_check_document');
    const r = await call('sandbox_render_diagram', { source: 'flowchart TD\n  A[Start] --> B[End]', output: 'svg' });
    expect(r.ok).toBe(true);
    expect(r.content).toBeUndefined();
    expect(typeof r.svg).toBe('string');
    expect(r.svg).toContain('<svg');
    expect(r.svg).not.toContain('currentColor');
  });
});
