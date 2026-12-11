import { describe, it, expect } from 'vitest';
import { buildDocument } from '../../pipeline/build.js';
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

const map: Resource = {
  id: 'map', typeId: 'figure', kind: 'bitmap', createdAt: 0, updatedAt: 0,
  bitmap: { fileId: 'resources/map.png', format: 'png', width: 400, height: 300 },
};

const MD = `# Title

Some text before the table.

| Name | Qty |
|:-----|----:|
| Apples | 3 |
| Pears \\| ripe | 12 |

More text after.

---

![A map of the town](pictures/map.png)

Read [the guide][g] or <https://example.org/x_y>.

[g]: https://postext.dev "Guide"
`;

function blocks(config?: PostextConfig) {
  const doc = buildDocument({ markdown: MD, resources: [map] }, config);
  return doc.pages.flatMap((p) => [...p.columns.flatMap((c) => c.blocks), ...(p.floats ?? [])]);
}

describe('GitHub-flavoured Markdown in the build (#1950)', () => {
  it('sets a pipe table and an image as resources where they stand', () => {
    const all = blocks();
    const tables = all.filter((b) => b.resourceBlock?.resource.kind === 'table');
    expect(tables.length).toBe(1);
    const rb = tables[0]!.resourceBlock!;
    expect(rb.resource.table!.model.rows.map((r) => r.map((c) => c.content))).toEqual([['Name', 'Qty'], ['Apples', '3'], ['Pears | ripe', '12']]);
    expect(rb.resource.table!.model.rows[1]![1]!.align).toBe('right');
    expect(rb.captionLines.length).toBe(0);
    const pictures = all.filter((b) => b.resourceBlock?.resource.kind === 'bitmap');
    expect(pictures.length).toBe(1);
    expect(pictures[0]!.resourceBlock!.resource.altText).toBe('A map of the town');
    const text = all.map((b) => b.lines?.map((l) => l.text).join(' ') ?? '').join('\n');
    expect(text).not.toContain('|');
    expect(text).not.toContain('---');
    expect(text).toContain('Read the guide or https://example.org/x_y.');
    expect(text).not.toContain('[g]');
  });

  it('leaves it all as text under markdown.compat none', () => {
    const all = blocks({ markdown: { compat: 'none' } });
    expect(all.some((b) => b.resourceBlock)).toBe(false);
    const text = all.map((b) => b.lines?.map((l) => l.text).join(' ') ?? '').join('\n');
    expect(text).toContain('| Name | Qty |');
  });

  it('sets a thematic break as a centred ornament when the design asks for one', () => {
    const doc = buildDocument({ markdown: 'One paragraph of text.\n\n***\n\nAnother paragraph.' }, { bodyText: { sectionBreak: { design: 'ornament', ornament: '⁂' } } });
    const all = doc.pages.flatMap((p) => p.columns.flatMap((c) => c.blocks));
    const mark = all.find((b) => b.lines?.some((l) => l.text === '⁂'));
    expect(mark).toBeDefined();
    expect(mark!.textAlign).toBe('center');
  });

  it('leaves blank lines for a thematic break by default', () => {
    const single: PostextConfig = { layout: { layoutType: 'single' } };
    const plain = buildDocument({ markdown: 'One.\n\nTwo.' }, single);
    const broken = buildDocument({ markdown: 'One.\n\n---\n\nTwo.' }, single);
    const y = (doc: typeof plain) => doc.pages[0]!.columns[0]!.blocks.at(-1)!.bbox.y;
    expect(y(broken)).toBeGreaterThan(y(plain));
  });
});
