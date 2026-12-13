import { describe, it, expect } from 'vitest';
import { buildDocument } from '../../pipeline/index.js';
import { renderToHtmlIndexed } from '../../html-backend/html-backend.js';
import type { PostextConfig } from '../../types.js';
import type { VDTBlock, VDTDocument } from '../../vdt.js';

// #1958: a ```mermaid fence is a diagram resource, drawn by Postext.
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

const FLOW = `flowchart LR
  A[Draft] --> B{Review}
  B -->|accepted| C[Typeset]
  B -->|changes| A
  C --> D((Print))`;

const md = (attrs = '', body = FLOW) => `# Process

Before the diagram.

\`\`\`mermaid${attrs ? ` {${attrs}}` : ''}
${body}
\`\`\`

After the diagram.
`;

const allBlocks = (doc: VDTDocument): VDTBlock[] => doc.pages.flatMap((p) => [...p.columns.flatMap((c) => c.blocks), ...(p.floats ?? [])]);
const diagramBlocks = (doc: VDTDocument) => allBlocks(doc).filter((b) => b.resourceBlock?.kind === 'diagram');

describe('diagram fences (#1958)', () => {
  it('sets an uncaptioned fence where it stands, unnumbered, as a drawing', () => {
    const doc = buildDocument({ markdown: md() });
    const blocks = diagramBlocks(doc);
    expect(blocks).toHaveLength(1);
    const rb = blocks[0]!.resourceBlock!;
    expect(rb.number).toBe('');
    expect(rb.score?.systems).toHaveLength(1);
    const sys = rb.score!.systems[0]!.system;
    expect(sys.items.length).toBeGreaterThan(10);
    expect(sys.svg).toContain('<svg');
    expect(sys.items.some((it) => it.type === 'text' && it.text === 'Review')).toBe(true);
    expect(rb.score?.diagram?.type).toBe('flowchart');
    expect(rb.score?.alt).toBeTruthy();
    expect(rb.bodyRect.width).toBeGreaterThan(0);
    expect(rb.bodyRect.height).toBeGreaterThan(0);
  });

  it('numbers a captioned fence as a figure', () => {
    const doc = buildDocument({ markdown: md('#fig-flow caption="Editorial process"') });
    const rb = diagramBlocks(doc)[0]!.resourceBlock!;
    expect(rb.resource.id).toBe('fig-flow');
    expect(rb.captionPrefix).toBeTruthy();
    expect(rb.number).not.toBe('');
  });

  it('keeps a {listing} fence a code listing', () => {
    const doc = buildDocument({ markdown: md('listing') });
    expect(diagramBlocks(doc)).toHaveLength(0);
    expect(allBlocks(doc).some((b) => b.type === 'code')).toBe(true);
  });

  it('reads fences as code with diagrams.enabled off', () => {
    const doc = buildDocument({ markdown: md() }, { diagrams: { enabled: false } } as PostextConfig);
    expect(diagramBlocks(doc)).toHaveLength(0);
  });

  it('still reads diagrams under markdown.compat none', () => {
    const doc = buildDocument({ markdown: md() }, { markdown: { compat: 'none' } } as PostextConfig);
    expect(diagramBlocks(doc)).toHaveLength(1);
  });

  it('scales a wide diagram down to its column', () => {
    const wide = `flowchart LR\n${Array.from({ length: 14 }, (_, i) => `  N${i}[Step number ${i}] --> N${i + 1}[Step number ${i + 1}]`).join('\n')}`;
    const doc = buildDocument({ markdown: md('', wide) });
    const b = diagramBlocks(doc)[0]!;
    const rb = b.resourceBlock!;
    expect(rb.score!.diagram!.scale).toBeLessThan(1);
    expect(rb.bodyRect.width).toBeLessThanOrEqual(b.bbox.width + 0.5);
  });

  it('shrinks a diagram taller than the page so it and its caption fit one page', () => {
    const tall = `flowchart TD\n${Array.from({ length: 24 }, (_, i) => `  N${i}[Step ${i}] --> N${i + 1}[Step ${i + 1}]`).join('\n')}`;
    const doc = buildDocument({ markdown: md('caption="A long process"', tall) });
    const b = diagramBlocks(doc)[0]!;
    const rb = b.resourceBlock!;
    const page = doc.pages.find((p) => [...p.columns.flatMap((c) => c.blocks), ...(p.floats ?? [])].includes(b))!;
    const area = page.columns[0]!.bbox;
    expect(rb.score!.diagram!.scale).toBeLessThan(1);
    expect(b.bbox.y + b.bbox.height).toBeLessThanOrEqual(area.y + area.height + 0.5);
    // fit 'natural' keeps it at its own size.
    const natural = buildDocument({ markdown: md('caption="A long process"', tall) }, { diagrams: { fit: 'natural' } } as PostextConfig);
    expect(diagramBlocks(natural)[0]!.resourceBlock!.score!.diagram!.scale).toBe(1);
  });

  it('draws every supported type', () => {
    const sources = [
      'sequenceDiagram\n  Alice->>Bob: Hello\n  Bob-->>Alice: Hi',
      'stateDiagram-v2\n  [*] --> Still\n  Still --> Moving\n  Moving --> [*]',
      'classDiagram\n  Animal <|-- Duck\n  Animal : +int age\n  class Duck{\n    +swim()\n  }',
      'erDiagram\n  CUSTOMER ||--o{ ORDER : places\n  ORDER ||--|{ LINE : contains',
      'pie title Pets\n  "Dogs" : 386\n  "Cats" : 85',
      'xychart-beta\n  title "Sales"\n  x-axis [jan, feb, mar]\n  y-axis "Revenue" 0 --> 100\n  bar [30, 60, 90]\n  line [20, 50, 80]',
      'quadrantChart\n  title Reach\n  x-axis Low --> High\n  y-axis Low --> High\n  quadrant-1 Expand\n  quadrant-2 Promote\n  quadrant-3 Re-evaluate\n  quadrant-4 Improve\n  A: [0.3, 0.6]\n  B: [0.45, 0.23]',
    ];
    for (const s of sources) {
      const doc = buildDocument({ markdown: md('', s) });
      const rb = diagramBlocks(doc)[0]?.resourceBlock;
      expect(rb, s).toBeDefined();
      expect(rb!.score!.diagram!.failed, s).toBeUndefined();
      expect(rb!.score!.systems[0]!.system.items.length, s).toBeGreaterThan(3);
    }
  });

  it('paints the drawing into the HTML as an inline SVG named by its alt text', () => {
    const doc = buildDocument({ markdown: md('alt="How a book moves from draft to print"') });
    const html = renderToHtmlIndexed(doc).html;
    expect(html).toContain('role="img" aria-label="How a book moves from draft to print"');
    expect(html).toContain('<svg');
  });
  it('takes the book\'s own look over the theme', () => {
    const doc = buildDocument({ markdown: md() }, { diagrams: { node: { fill: { hex: '#ff0000', model: 'rgb' } } } } as PostextConfig);
    const items = diagramBlocks(doc)[0]!.resourceBlock!.score!.systems[0]!.system.items;
    expect(items.some((it) => it.type === 'path' && it.fill && it.color === '#ff0000')).toBe(true);
  });

  it('draws a fence in the theme it names', () => {
    const doc = buildDocument({ markdown: md('theme=blueprint') });
    const svg = diagramBlocks(doc)[0]!.resourceBlock!.score!.systems[0]!.system.svg;
    expect(svg.toLowerCase()).toContain('#1e4d8c');
  });

  it('reports a source it cannot read and one under its smallest scale', () => {
    const bad = buildDocument({ markdown: md('', 'sankey-beta\n  a,b,1') });
    const w = (bad.contentWarnings ?? []).filter((x) => x.kind === 'diagram');
    expect(w.map((x) => (x as { problem: string }).problem)).toContain('typeUnsupported');
    const wide = `flowchart LR\n${Array.from({ length: 20 }, (_, i) => `  N${i}[A long step label ${i}] --> N${i + 1}[A long step label ${i + 1}]`).join('\n')}`;
    const doc = buildDocument({ markdown: md('', wide) });
    const problems = (doc.contentWarnings ?? []).filter((x) => x.kind === 'diagram').map((x) => (x as { problem: string }).problem);
    expect(problems).toContain('scaled');
  });

  it('pins older books to listings when their text has a mermaid fence', async () => {
    const { migrateConfig } = await import('../../bundle/index.js');
    const out = migrateConfig({} as PostextConfig, 23, { content: md() }) as PostextConfig;
    expect(out.diagrams?.enabled).toBe(false);
    const clean = migrateConfig({} as PostextConfig, 23, { content: '# No diagrams' }) as PostextConfig;
    expect(clean.diagrams).toBeUndefined();
  });
});
