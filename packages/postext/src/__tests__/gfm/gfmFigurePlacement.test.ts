import { describe, it, expect } from 'vitest';
import { buildDocument } from '../../pipeline/build.js';
import { gfmContent } from '../../pipeline/resources/gfmResources.js';
import type { PostextConfig, Resource } from '../../types.js';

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

const plot: Resource = {
  id: 'plot', typeId: 'figure', kind: 'bitmap', createdAt: 0, updatedAt: 0,
  bitmap: { fileId: 'figures/plot.png', format: 'png', width: 400, height: 900 },
};

const words = (n: number) => Array.from({ length: n }, (_, k) => `word${k}`).join(' ');
const MD = `# Paper\n\n${words(500)}\n\n![A tall plot](figures/plot.png)\n\n${words(300)}\n\n\`\`\`mermaid\ngraph TD\n  A --> B\n\`\`\`\n\n![Titled](figures/plot.png "A numbered plot")\n`;

function made(config?: PostextConfig) {
  return gfmContent({ markdown: MD, resources: [plot] }, config).resources!.filter((r) => r.id !== 'plot');
}

describe('markdown.figurePlacement (#2431)', () => {
  it('sets an untitled image and an uncaptioned diagram where they stand by default', () => {
    const all = made();
    const image = all.find((r) => r.kind === 'bitmap' && !r.caption);
    const titled = all.find((r) => r.caption);
    const diagram = all.find((r) => r.kind === 'diagram');
    expect(image!.placement?.position).toBe('here');
    expect(image!.kind).toBe('bitmap');
    expect(titled!.caption).toBe('A numbered plot');
    expect(titled!.placement).toBeUndefined();
    expect(diagram!.kind).toBe('diagram');
    expect(diagram!.placement?.position).toBe('here');
  });

  it('floats them when asked, and leaves a titled figure as it was', () => {
    for (const position of ['auto', 'top', 'bottom'] as const) {
      const all = made({ markdown: { figurePlacement: position } });
      const untitled = all.filter((r) => !r.caption);
      expect(untitled.length).toBe(2);
      for (const r of untitled) expect(r.placement?.position).toBe(position);
      expect(all.find((r) => r.caption)!.placement).toBeUndefined();
    }
  });

  it('lets text run on past a figure that floats instead of leaving the column empty', () => {
    const md = `# Paper\n\n${words(220)}\n\n![A tall plot](figures/plot.png)\n\n${words(400)}\n`;
    const columnGap = (config?: PostextConfig) => {
      const doc = buildDocument({ markdown: md, resources: [plot] }, config);
      const page = doc.pages.find((p) => [...p.columns.flatMap((c) => c.blocks), ...(p.floats ?? [])].some((b) => b.resourceBlock?.resource.kind === 'bitmap'))!;
      const at = doc.pages.indexOf(page);
      // How far the text of the page before the picture's ends from the foot.
      const before = doc.pages[Math.max(0, at - 1)]!;
      const col = before.columns[0]!;
      const last = col.blocks[col.blocks.length - 1]!;
      return { pages: doc.pages.length, gap: col.bbox.y + col.bbox.height - (last.bbox.y + last.bbox.height) };
    };
    const here = columnGap();
    const auto = columnGap({ markdown: { figurePlacement: 'auto' } });
    expect(auto.gap).toBeLessThan(here.gap);
  });
});
