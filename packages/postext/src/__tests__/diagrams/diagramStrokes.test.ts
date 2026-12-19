import { describe, it, expect } from 'vitest';
import { renderDiagramFor } from '../../pipeline/resources/diagramStandalone.js';
import { CONFIG_VERSION, migrateConfig, pinLegacyDiagramStrokes } from '../../bundle/configVersion.js';
import { resolveDiagramsConfig, stripDiagramsDefaults } from '../../defaults/resources/diagrams.js';
import type { PostextConfig } from '../../types.js';

// #2429: a diagram scaled down to its column keeps strokes that print.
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

// Wide enough to be scaled to about half its size in a column.
const WIDE = `flowchart LR
  A[Receive the order] --> B[Check the stock] --> C[Pick the items] --> D[Pack the parcel] --> E[Print the label] --> F[Hand it over] --> G[Confirm delivery]`;

const PT = 96 / 72;
const narrow: PostextConfig = { page: { width: { value: 110, unit: 'mm' }, height: { value: 180, unit: 'mm' } } } as PostextConfig;

describe('diagram strokes under scaling (#2429)', () => {
  it('draws a stroke the scale would take under minStrokeWidth that thick, with no hairline warning', () => {
    const r = renderDiagramFor({ source: WIDE, format: 'mermaid' }, narrow);
    expect(r.scale).toBeLessThan(0.6);
    expect(r.minStrokePx).toBeGreaterThanOrEqual(0.25 * PT - 1e-6);
    expect(r.problems.some((p) => p.problem === 'hairline')).toBe(false);
    // The SVG and the items agree.
    const widths = [...r.render.drawing.svg.matchAll(/stroke-width="([\d.]+)"/g)].map((m) => Number(m[1]));
    expect(Math.min(...widths) * r.scale).toBeGreaterThanOrEqual(0.25 * PT - 0.01);
  });

  it('keeps the theme\'s strokes, and warns, with thickenStrokes off', () => {
    const r = renderDiagramFor({ source: WIDE, format: 'mermaid' }, { ...narrow, diagrams: { print: { thickenStrokes: false } } });
    expect(r.scale).toBeLessThan(0.6);
    expect(r.problems.some((p) => p.problem === 'hairline')).toBe(true);
  });

  it('leaves a diagram that is not scaled as it was', () => {
    const src = 'flowchart TB\n  A --> B';
    const on = renderDiagramFor({ source: src, format: 'mermaid' }, undefined);
    const off = renderDiagramFor({ source: src, format: 'mermaid' }, { diagrams: { print: { thickenStrokes: false } } });
    expect(on.scale).toBe(1);
    expect(on.render.drawing.svg).toBe(off.render.drawing.svg);
  });

  it('defaults to on and strips the default', () => {
    expect(resolveDiagramsConfig(undefined, undefined).print.thickenStrokes).toBe(true);
    expect(resolveDiagramsConfig({ print: { thickenStrokes: false } }, undefined).print.thickenStrokes).toBe(false);
    expect(stripDiagramsDefaults({ print: { thickenStrokes: true } })).toBeUndefined();
    expect(stripDiagramsDefaults({ print: { thickenStrokes: false } })).toEqual({ print: { thickenStrokes: false } });
  });
});

describe('pinLegacyDiagramStrokes (rules 28)', () => {
  const fence = '```mermaid\nflowchart LR\n  A --> B\n```\n';
  it('pins a configuration stored under 27 whose text holds a diagram', () => {
    expect(CONFIG_VERSION).toBe(29);
    const out = migrateConfig({ diagrams: { theme: 'ink' } } as PostextConfig, 27, { content: [fence] });
    expect(out.diagrams).toEqual({ theme: 'ink', print: { thickenStrokes: false } });
    expect(migrateConfig({} as PostextConfig, 27, { content: ['```dot\ndigraph { a -> b }\n```\n'] }).diagrams?.print?.thickenStrokes).toBe(false);
  });

  it('leaves a book without diagrams, a current one, and one that names the setting', () => {
    const plain = {} as PostextConfig;
    expect(migrateConfig(plain, 27, { content: ['# Text only\n'] })).toBe(plain);
    const current = {} as PostextConfig;
    expect(migrateConfig(current, CONFIG_VERSION, { content: [fence] })).toBe(current);
    const named = { diagrams: { print: { thickenStrokes: true } } } as PostextConfig;
    expect(pinLegacyDiagramStrokes(named)).toBe(named);
  });

  it('pins when the chapters are not passed', () => {
    expect(migrateConfig({} as PostextConfig, 27).diagrams?.print?.thickenStrokes).toBe(false);
  });
});
