// Test kit: small laid-out documents with a deterministic measurer, built
// with the engine's public API only.

import { buildDocument } from 'postext';
import type { PostextConfig, Resource, VDTDocument } from 'postext';

// Match the canvas advances at 72 dpi. The flow fixtures set eight
// point body text. The composed frame fixtures set it at ten points.
import { readFileSync } from 'node:fs';
import { afterAll } from 'vitest';
import { noteMeasuredFace, forgetMeasuredFaces } from 'postext/shaping';
import { packagedLayoutId } from 'postext/worker';

let previous: number | undefined;
function measureAt(size: number): void {
  if (!packagedLayoutId || previous === size) return;
  if (previous !== undefined) forgetMeasuredFaces(['EB Garamond']);
  previous = size;
  for (const [weight, width] of [[400, 7], [700, 8]] as const) {
    const advance = width * 1000 / size;
    const file = new URL(`../../../postext/src/__tests__/fixtures/measurement/Unit${advance}.ttf`, import.meta.url);
    const bytes = readFileSync(file);
    for (const slant of ['normal', 'italic'] as const) {
      if (!noteMeasuredFace('EB Garamond', weight, slant, bytes)) throw new Error('Invalid test font');
    }
  }
}
afterAll(() => {
  if (previous !== undefined) forgetMeasuredFaces(['EB Garamond']);
});

// Deterministic stub: every character is 7 px wide, bold ones 8 px.
class StubCtx {
  font = '';
  measureText(s: string): { width: number } {
    return { width: s.length * (/bold|700/.test(this.font) ? 8 : 7) };
  }
}
(globalThis as unknown as { OffscreenCanvas: unknown }).OffscreenCanvas = class {
  getContext(): StubCtx {
    return new StubCtx();
  }
};

export const mm = (value: number) => ({ value, unit: 'mm' as const });

export const LOREM = 'Typesetting is the composition of text by means of arranging physical type or its digital equivalents. Stored letters and other symbols are retrieved and ordered according to the language orthography for visual display. Characteristically a justified column of text is set with even spaces between words, and long compound words such as internationalization and representativeness get hyphenated at the end of lines.';

export function config(over: Partial<PostextConfig> = {}): PostextConfig {
  return {
    page: { dpi: 72, width: mm(140), height: mm(200), margins: { top: mm(10), bottom: mm(10), left: mm(10), right: mm(10) } },
    layout: { layoutType: 'single' },
    bodyText: { textAlign: 'justify', firstLineIndent: mm(0), hyphenation: { enabled: true } },
    headings: { balancing: { enabled: false } },
    header: { elements: [] },
    footer: { elements: [] },
    ...over,
  } as PostextConfig;
}

export function build(markdown: string, cfg: PostextConfig, resources?: Resource[]): VDTDocument {
  measureAt(cfg.pageTemplates?.length ? 10 : 8);
  return buildDocument({ markdown, ...(resources ? { resources } : {}) }, cfg);
}
