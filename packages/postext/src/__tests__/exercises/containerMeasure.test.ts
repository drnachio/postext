import { describe, it } from 'vitest';
import { buildDocument } from '../../pipeline/build.js';
import { createMeasurementCache } from '../../measure/index.js';
import type { PostextConfig } from '../../types.js';

class StubCtx { font = ''; measureText(s: string): { width: number } { return { width: s.length * 7 }; } }
(globalThis as unknown as { OffscreenCanvas: unknown }).OffscreenCanvas = class { getContext(): StubCtx { return new StubCtx(); } };
const mm = (value: number) => ({ value, unit: 'mm' as const });
const pt = (value: number) => ({ value, unit: 'pt' as const });
const cfg: PostextConfig = {
  headings: { balancing: { enabled: false } },
  page: { width: mm(148), height: mm(210), margins: { top: mm(15), bottom: mm(15), left: mm(15), right: mm(15) } },
  layout: { layoutType: 'single' },
  calloutStyles: [{ id: 'panel', border: { enabled: true, width: pt(0.65) }, padding: { top: pt(15), right: pt(15), bottom: pt(8), left: pt(15) } }],
} as PostextConfig;
const md = `:::callout{type="panel"}

:::exercise{type="match"}
Match each group with its description.
- Refugees -> Left for a neighbouring country
- Internally displaced people -> Moved to another region of the country
:::

:::exercise{type="open" lines=3}
What would you ask?
:::

:::
`;
describe('repro', () => {
  it('dumps', () => {
    const doc = buildDocument({ markdown: md }, cfg, createMeasurementCache());
    for (const b of doc.blocks) console.log(b.type, b.containerId, b.calloutPath, JSON.stringify(b.bbox), b.type === 'callout' ? b.callout?.styleId ?? '' : '');
    const pl = doc.blocks.filter((b) => b.type === 'callout');
    for (const b of pl) { const o = b.designOverlay; if (!o) continue; console.log('slot', JSON.stringify(o.bbox)); for (const d of o.blocks) console.log('  ', d.kind, JSON.stringify(d.bbox), (d as { text?: string }).text ?? '', JSON.stringify((d as {lines?: unknown}).lines ?? '').slice(0,200)); }
    console.log(JSON.stringify(doc.warnings?.map((w: { kind?: string }) => w.kind) ?? []));
  });
});
