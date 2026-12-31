// Consistency invariants between the twelve guide editions inside
// `postext-guide.postext`, their resolved configurations and the layout engine.

import { beforeAll, describe, expect, it } from 'vitest';
import { buildDocument, resolveCjkConfig, type PostextConfig } from 'postext';
import { folioOfBook } from 'postext/production';
import { BUILTIN_PRESET_LOCALES, loadPostextGuide, type GuideLang, type LoadedPreset } from '../presets/index.js';
import { buildHtmlConfigOverride } from '../viewport/html/HtmlPreview/configOverride.js';

class StubContext {
  font = '16px serif';
  letterSpacing = '0px';
  measureText(text: string) {
    const em = parseFloat(this.font.split(/\s+/).find((t) => t.endsWith('px')) ?? '16');
    return {
      width: [...text].length * em,
      actualBoundingBoxAscent: em * 0.88,
      actualBoundingBoxDescent: em * 0.12,
      fontBoundingBoxAscent: em * 0.88,
      fontBoundingBoxDescent: em * 0.12,
    };
  }
}
(globalThis as unknown as { OffscreenCanvas: unknown }).OffscreenCanvas = class {
  getContext(): StubContext {
    return new StubContext();
  }
};

describe('built-in guide configuration and engine invariants', () => {
  const editions = new Map<GuideLang, LoadedPreset>();

  beforeAll(async () => {
    await Promise.all(
      BUILTIN_PRESET_LOCALES.map(async (lang) => {
        editions.set(lang, await loadPostextGuide(lang));
      }),
    );
  }, 60_000);

  it('ships the difficulty markers at the width of each edition’s exercise headings', () => {
    for (const [lang, { config, fonts }] of editions) {
      const expected = lang === 'ar' ? 'Guide Levels Narrow' : 'Guide Levels';
      expect(config.symbolFont, lang).toBe(expected);
      const variant = config.customFonts?.find((family) => family.name === expected)?.variants[0];
      expect(variant?.format, lang).toBe('woff2');
      const marker = fonts.find((font) => font.fileId === variant?.fileId);
      expect(marker?.buffer.byteLength, lang).toBeGreaterThan(0);
    }
  });

  it('keeps the fixed Chinese grid legible without borrowing the reader’s fonts', () => {
    const sample = '曹雪芹著《红楼梦》（又名《石头记》）。';
    for (const [lang, { resources, blobs }] of editions) {
      const file = resources.find(r => r.id === 'cjk-composition')?.svg?.fileId;
      const image = blobs.find(blob => blob.fileId === file);
      const drawing = new TextDecoder().decode(image?.bytes);
      expect(drawing, lang).toContain(`<title>${sample}</title>`);
      const cells = [...drawing.matchAll(/<use href="#(grid-[\da-f]+)"[^>]+aria-label="(.)"/gu)];
      expect(cells.map(cell => cell[2]).join(''), lang).toBe(sample.repeat(3));
      for (const id of new Set(cells.map(cell => cell[1]))) {
        expect(drawing, lang).toContain(`<path id="${id}" d="M`);
      }
    }
  });

  it('gives every edition valid body typography and matching Folio 3D settings', () => {
    for (const lang of BUILTIN_PRESET_LOCALES) {
      const { config } = editions.get(lang)!;
      expect(config.bodyText?.fontSize?.unit, lang).toBe('pt');
      expect(config.bodyText?.lineHeight?.unit, lang).toBe('pt');
      expect(config.bodyText!.lineHeight!.value, lang).toBeGreaterThan(config.bodyText!.fontSize!.value);
      expect(config.folio?.paper?.type, lang).toBe('coatedGloss');
      expect(config.folio?.paper?.grammage, lang).toBe(170);
      expect(config.folio?.surface?.type, lang).toBe('felt');
      expect(config.folio?.lighting?.environment, lang).toBe('studio');
      expect(folioOfBook(config)?.binding?.type, lang).toBe('paperback');
    }
  });

  it('sets Chinese and Japanese editions in vertical-rl with script-appropriate rules', () => {
    const zh = editions.get('zh-Hans')!.config;
    const zhCjk = resolveCjkConfig(zh.cjk, zh.locale);
    expect(zh.layout?.writingMode).toBe('vertical-rl');
    expect(zhCjk.region).toBe('mainland');
    expect(zh.headings?.levels?.find((l) => l.level === 1)?.numberingTemplate).toMatch(/\{1:[一二三四五六七八九十]\}/);
    expect(zh.bodyText?.firstLineIndent).toEqual({ value: 2, unit: 'em' });

    const ja = editions.get('ja')!.config;
    expect(ja.layout?.writingMode).toBe('vertical-rl');
    expect(ja.headings?.levels?.find((l) => l.level === 1)?.numberingTemplate).toBe('第{1:一}章');
    expect(ja.bodyText?.firstLineIndent).toEqual({ value: 1, unit: 'em' });
    expect(ja.page?.pageNumbering?.format).toBe('decimal');
  });

  it('gives the HTML view’s vertical lines the length determined by viewport height', () => {
    const paragraph = '此開卷第一回也。作者自云：因曾歷過一番夢幻之後，故將真事隱去，而借「通靈」之說，撰此《石頭記》一書也。'.repeat(6);
    const base: PostextConfig = { locale: 'zh-Hant', layout: { layoutType: 'single', writingMode: 'vertical-rl' } };
    const linesAt = (screenWidth: number, screenHeight: number): string[] => {
      const config = buildHtmlConfigOverride(base, {
        fontScale: 1,
        columnMode: 'multi',
        pageWidthPx: screenWidth,
        layoutType: 'single',
        viewportHeightPx: screenHeight,
        locale: 'en',
        optimalLineBreaking: false,
      });
      const doc = buildDocument({ markdown: paragraph }, config);
      return doc.blocks.filter((b) => b.type === 'paragraph').flatMap((b) => b.lines.map((l) => l.text));
    };
    const lines = linesAt(600, 500);
    expect(lines.length).toBeGreaterThan(2);
    expect(linesAt(1200, 500)).toEqual(lines);
    expect(linesAt(600, 900)[0]!.length).toBeGreaterThan(lines[0]!.length);
  });
});
