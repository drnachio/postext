import { beforeEach, describe, expect, it } from 'vitest';
import { buildDocument } from '../../../pipeline/index.js';
import { createMeasurementCache } from '../../../measure/index.js';
import { renderToHtml } from '../../../html-backend/html-backend.js';
import { renderBlock } from '../../../canvas-backend/blockRender.js';
import type { PostextConfig, VDTBlock, VDTDocument } from '../../../index.js';
import { fontPx } from '../../fontPx.js';

// What a container's `lang` gives its blocks besides the hyphenation
// (#1747): the shaping language and the word ties; letterspaced words; the
// steps of a stepped line.

const measured: { text: string; lang: string }[] = [];
class StubCtx {
  font = '';
  lang = 'inherit';
  letterSpacing = '0px';
  measureText(text: string): { width: number } {
    measured.push({ text, lang: this.lang });
    return { width: text.length * parseFloat(fontPx(this.font)?.[1] ?? '16') * 0.5 };
  }
}
(globalThis as unknown as { OffscreenCanvas: unknown }).OffscreenCanvas = class {
  getContext(): StubCtx {
    return new StubCtx();
  }
};

const pt = (value: number) => ({ value, unit: 'pt' as const });
const config = (extra: Partial<PostextConfig> = {}, width = 400, height = 300): PostextConfig => ({
  locale: 'ru',
  page: { dpi: 72, width: pt(width), height: pt(height), margins: { top: pt(20), bottom: pt(20), left: pt(20), right: pt(20) } },
  layout: { layoutType: 'single' },
  bodyText: { fontFamily: 'Stub', fontSize: pt(20), lineHeight: pt(26), textAlign: 'left', firstLineIndent: pt(0) },
  header: { elements: [] },
  footer: { elements: [] },
  ...extra,
});
const build = (markdown: string, cfg = config()): VDTDocument => buildDocument({ markdown }, cfg, createMeasurementCache());
const texts = (doc: VDTDocument): string[] => doc.blocks.flatMap((b) => b.lines.map((l) => (l.segments ?? []).map((s) => s.text).join('')));

beforeEach(() => {
  measured.length = 0;
});

describe('a passage in another language', () => {
  const doc = () => build('**Русский** текст.\n\n:::paragraphs{lang=bg}\n**Български** текст.\n:::\n');

  it('is measured in it and carries it to the renderers', () => {
    const d = doc();
    expect(measured.filter((m) => m.text.includes('Български')).map((m) => m.lang)).toContain('bg');
    expect(measured.some((m) => m.text.includes('Русский') && m.lang === 'ru')).toBe(true);
    const langs = d.blocks.map((b) => [...new Set(b.lines.flatMap((l) => (l.segments ?? []).filter((s) => s.kind === 'text').map((s) => s.lang)))]);
    expect(langs).toEqual([[undefined], ['bg']]);
    expect(renderToHtml(d)).toContain('lang="bg"');
  });

  it('ties its own short words', () => {
    // «бо» is a preposition in Tajik alone.
    const tied = (lang: string) => texts(build(`:::paragraphs{lang=${lang}}\nшшшшшшшшшшш бо шшшшшшшшшшшшшшшшшшшш шшшшшш\n:::\n`, config({}, 190)));
    expect(tied('ru')[0]).toContain('бо');
    expect(tied('tg')[0]).not.toContain('бо');
  });

  it('is tied in a document whose language ties nothing', () => {
    const lines = texts(build(':::paragraphs{lang=ru}\nшшшшшшшшшшш во шшшшшшшшшшшшшшшшшшшш шшшшшш\n:::\n', config({ locale: 'es' }, 190)));
    expect(lines[0]).not.toContain('во');
  });
});

describe('letterspaced words', () => {
  it('are painted with the spacing they were measured with on an ordinary line', () => {
    const doc = build('Это :span[важно]{style=r} всем.', config({ characterStyles: [{ id: 'r', name: 'r', letterSpacing: { value: 0.2, unit: 'em' } }] }));
    const painted: { text: string; spacing: string }[] = [];
    const ctx = new Proxy({ letterSpacing: '0px', font: '', measureText: (t: string) => ({ width: t.length * 10 }), fillText(this: { letterSpacing: string }, text: string) { painted.push({ text, spacing: this.letterSpacing }); } } as Record<string, unknown>, {
      get: (o, k) => (k in o ? o[k as string] : () => undefined),
      set: (o, k, v) => { o[k as string] = v; return true; },
    });
    const block = doc.blocks[0] as VDTBlock;
    renderBlock(ctx as unknown as CanvasRenderingContext2D, block, block.bbox.width, block.bbox.x);
    const word = painted.filter((p) => 'важно'.includes(p.text) && p.text.length > 0);
    expect(word.length).toBeGreaterThan(0);
    expect(word.every((p) => parseFloat(p.spacing) === 4)).toBe(true);
    expect(painted.filter((p) => p.text.includes('всем')).every((p) => parseFloat(p.spacing) === 0)).toBe(true);
  });
});

describe('stepped verse', () => {
  it('never parts a step from its line at a column end', () => {
    const line = 'аааа\n+ бббб\n+ вввв\n';
    const doc = build(`:::verse{align=start}\n${line.repeat(8)}:::\n`, config({ bodyText: { ...config().bodyText, avoidOrphans: false, avoidWidows: false } }, 400, 40 + 26 * 5));
    const firsts = doc.blocks.map((b) => b.lines[0]?.verseLine?.stepped);
    expect(doc.blocks.length).toBeGreaterThan(2);
    expect(firsts.every((s) => s === undefined)).toBe(true);
  });
});
