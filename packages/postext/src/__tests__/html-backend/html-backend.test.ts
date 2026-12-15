import { describe, it, expect } from 'vitest';
import { buildDocument } from '../../pipeline/index.js';
import { renderToHtmlIndexed } from '../../html-backend/html-backend.js';
import type { PostextConfig } from '../../types.js';

// Deterministic text measurement stub (no DOM in the node test env).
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

const pt = (value: number) => ({ value, unit: 'pt' as const });

const config: PostextConfig = {
  page: {
    width: pt(360),
    height: pt(240),
    margins: { top: pt(18), bottom: pt(18), left: pt(18), right: pt(18) },
  },
  headings: { levels: [{ level: 1, breakBefore: { enabled: true, parity: 'any' } }] },
  parts: {
    margins: { top: pt(60), left: pt(30), right: pt(24), bottom: pt(12) },
    design: {
      elements: [{
        kind: 'box', id: 'partBg',
        placement: { anchor: { to: 'bleed', edge: 'top-left' }, size: { width: 'fill', height: 'fill' } },
        style: { backgroundColor: { hex: '#e3e0d6', model: 'hex' } },
      }],
    },
  },
  header: {
    elements: [{
      kind: 'text', id: 'running', content: 'Running head', fontSize: pt(8), overflow: 'clip',
      placement: { anchor: { to: 'container', edge: 'top-left' } },
    }],
  },
};

const markdown = `:::part{number="I" title="Foundations"}
1. First chapter
2. Second chapter
:::

# One

Body text.`;

describe('renderToHtmlIndexed paint order', () => {
  it('paints the part opener band under the body blocks and the header over them', () => {
    const doc = buildDocument({ markdown }, config);
    const part = doc.pages.find((p) => p.partInfo)!;
    expect(part.openerBand).toBeDefined();
    expect(part.columns[0]!.blocks.length).toBeGreaterThan(0);

    const rendered = renderToHtmlIndexed(doc, { mode: 'single' });
    const page = rendered.pages[part.index]!;
    const bandAt = page.innerHtml.indexOf('background:#e3e0d6');
    const firstBlockAt = page.innerHtml.indexOf('class="pt-block"');
    expect(bandAt).toBeGreaterThanOrEqual(0);
    expect(firstBlockAt).toBeGreaterThanOrEqual(0);
    // Absolute positioning paints in source order: band first = underneath.
    expect(bandAt).toBeLessThan(firstBlockAt);

    // The header is emitted after the blocks (on top), and the block list
    // still drives per-block patching.
    // The head is set a box per word, each where the canvas that measured
    // it puts it (#770): the browser would kern the letters beside a
    // space, where the canvas shapes word by word.
    const head = '<span style="position:absolute;left:0.000px;top:0;">Running</span>';
    const headerAt = page.innerHtml.indexOf(head);
    expect(headerAt).toBeGreaterThan(firstBlockAt);
    expect(page.blocks.map((b) => b.id)).toEqual(part.columns[0]!.blocks.map((b) => b.id));
    expect(page.innerHtml.startsWith(page.blocks[0]!.html)).toBe(false);
    // The non-block markup is exposed on its own so a block-level patcher
    // can notice a design-only change.
    expect(page.decorationHtml).toContain('background:#e3e0d6');
    expect(page.decorationHtml).toContain(head);
    expect(page.decorationHtml).not.toContain('pt-block');
  });
});

describe('renderToHtmlIndexed nested callouts', () => {
  it('paints a nested box inside its parent, under the nested text', () => {
    const markdown = [
      ':::callout{type="card"}', 'Statement.', '',
      ':::callout{type="answer"}', 'Inner answer.', ':::', ':::',
    ].join('\n');
    const doc = buildDocument({ markdown }, {
      page: { width: pt(360), height: pt(240), margins: { top: pt(18), bottom: pt(18), left: pt(18), right: pt(18) } },
      calloutStyles: [
        { id: 'card', background: { hex: '#dde8f3', model: 'hex' } },
        { id: 'answer', background: { hex: '#fffffe', model: 'hex' }, borderRadius: pt(4) },
      ],
    });
    const html = renderToHtmlIndexed(doc, { mode: 'single' }).pages[0]!.innerHtml;
    const outerAt = html.indexOf('background:#dde8f3');
    const innerAt = html.indexOf('background:#fffffe');
    expect(outerAt).toBeGreaterThanOrEqual(0);
    expect(innerAt).toBeGreaterThan(outerAt);
    expect(html.slice(innerAt, innerAt + 120)).toContain('border-radius:');
    const innerText = doc.blocks.find((b) => b.calloutPath && b.type !== 'callout')!;
    expect(html.indexOf(`data-block="${innerText.id}"`)).toBeGreaterThan(innerAt);
  });
});

describe('renderToHtmlIndexed page clipping', () => {
  it('clips page-anchored elements extending past the page edge with overflow:hidden', () => {
    const doc = buildDocument({ markdown: '# Cover\n\nBody.' }, config);
    const rendered = renderToHtmlIndexed(doc, { mode: 'single' });
    const openTag = rendered.html.slice(rendered.html.indexOf('<div class="pt-page"'), rendered.html.indexOf('>', rendered.html.indexOf('<div class="pt-page"')) + 1);
    expect(openTag).toContain('overflow:hidden;');
  });
});

describe('renderToHtmlIndexed column rules', () => {
  it('emits column rules inside the flow container for multi-column and RTL one-and-a-half layouts', () => {
    const doc = buildDocument({ markdown: 'Paragraph one.\n\nParagraph two.' }, {
      locale: 'ar',
      page: { width: pt(360), height: pt(240), margins: { top: pt(18), bottom: pt(18), left: pt(18), right: pt(18) } },
      layout: {
        layoutType: 'oneAndHalf',
        sideColumnRole: 'floats',
        sideColumnSide: 'outer',
        sideColumnPercent: 30,
        gutterWidth: pt(12),
        columnRule: { enabled: true, color: { hex: '#3a312a', model: 'hex' }, lineWidth: pt(0.6) },
      },
    });
    const page = renderToHtmlIndexed(doc, { mode: 'single' }).pages[0]!;
    expect(page.innerHtml).toContain('class="pt-column-rule"');
    expect(page.innerHtml).toContain('background:#3a312a;');
    expect(page.decorationHtml).toContain('class="pt-column-rule"');
    // Inside the mirrored flow wrapper so RTL mirroring applies automatically.
    expect(page.innerHtml.indexOf('pt-flow-mirrored')).toBeLessThan(page.innerHtml.indexOf('class="pt-column-rule"'));
  });

  it('omits column rules when disabled', () => {
    const doc = buildDocument({ markdown: 'Paragraph one.' }, {
      page: { width: pt(360), height: pt(240), margins: { top: pt(18), bottom: pt(18), left: pt(18), right: pt(18) } },
      layout: { layoutType: 'double', gutterWidth: pt(12), columnRule: { enabled: false } },
    });
    const page = renderToHtmlIndexed(doc, { mode: 'single' }).pages[0]!;
    expect(page.innerHtml).not.toContain('pt-column-rule');
  });
});
