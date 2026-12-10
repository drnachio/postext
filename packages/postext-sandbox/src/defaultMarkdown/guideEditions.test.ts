import { beforeAll, describe, expect, it } from 'vitest';
import { BUILTIN_PRESET_LOCALES, loadPostextGuide, type GuideLang, type LoadedPreset } from '../presets/index.js';

const stripFences = (md: string): string => md.replace(/^```[\s\S]*?^```/gm, '');
// `:ref{id="…"}` in prose outside code fences (inline code examples skipped).
const refsOf = (md: string): string[] => [...stripFences(md).replace(/`[^`]*`/g, '').matchAll(/:ref\{id="([^"…]+)"/g)].map((m) => m[1]!);
const h1s = (md: string): string[] => [...stripFences(md).matchAll(/^# (.+?)(?:\s*\{.*\})?$/gm)].map((m) => m[1]!.trim());
/** Han, kana and the CJK marks and full-width forms. */
const HAN = /[㐀-鿿　-〿぀-ヿ＀-￯]/;

describe('the twelve editions of the guide', () => {
  const editions = new Map<GuideLang, LoadedPreset>();
  const fullText = new Map<GuideLang, string>();

  beforeAll(async () => {
    await Promise.all(
      BUILTIN_PRESET_LOCALES.map(async (lang) => {
        const loaded = await loadPostextGuide(lang);
        editions.set(lang, loaded);
        fullText.set(lang, loaded.chapters.map((c) => c.markdown).join('\n\n'));
      }),
    );
  }, 60_000);

  it('have the same twenty-one chapters, five parts and figure references', () => {
    const en = editions.get('en')!;
    const enRefs = [...new Set(refsOf(fullText.get('en')!))].sort();
    expect(en.chapters).toHaveLength(21);
    for (const lang of BUILTIN_PRESET_LOCALES) {
      const loaded = editions.get(lang)!;
      const md = fullText.get(lang)!;
      expect(loaded.chapters.length, lang).toBe(21);
      expect((md.match(/^:::part\{/gm) ?? []).length, lang).toBe(5);
      expect([...new Set(refsOf(md))].sort(), lang).toEqual(enRefs);
    }
  });

  it('mention only resources the guide ships, including cjk-composition and the showreel video', () => {
    for (const lang of BUILTIN_PRESET_LOCALES) {
      const loaded = editions.get(lang)!;
      const md = fullText.get(lang)!;
      const ids = new Set(loaded.resources.map((r) => r.id));
      const anchors = new Set([
        ...md.matchAll(/^#+ .*\{#([\w-]+)/gm),
        ...md.matchAll(/^:::strip\{.*\bid=([\w-]+)/gm),
      ].map((m) => m[1]));
      for (const id of refsOf(md)) {
        expect(ids.has(id) || anchors.has(id), `${lang}: ${id}`).toBe(true);
      }
      expect(refsOf(md), lang).toContain('cjk-composition');
      const videoIds = loaded.resources.filter((r) => r.kind === 'video').map((r) => r.id);
      expect(videoIds.length, lang).toBeGreaterThanOrEqual(1);
      for (const vid of videoIds) expect(refsOf(md), `${lang}: ${vid}`).toContain(vid);
    }
  });

  it('keep braces and dollar signs out of heading attributes', () => {
    for (const lang of BUILTIN_PRESET_LOCALES) {
      const md = fullText.get(lang)!;
      for (const [, attrs] of md.matchAll(/^#+ .*?\{(.*)\}$/gm)) {
        for (const [, value] of attrs!.matchAll(/="([^"]*)"/g)) {
          expect(value, lang).not.toMatch(/[{}$]/);
        }
      }
    }
  });

  it('set no Chinese or Japanese in the Latin, Greek, Russian and Arabic editions, whose faces have no glyphs for it', () => {
    for (const lang of ['en', 'es', 'ca', 'pt-BR', 'fr', 'de', 'it', 'ar', 'el', 'ru'] as const) {
      expect(fullText.get(lang)!, lang).not.toMatch(HAN);
    }
  });

  it('write the Arabic edition in Arabic, with its Latin brand title and no manual tatweel', () => {
    const md = fullText.get('ar')!;
    expect(md).toMatch(/^title: "Postext"$/m);
    const arabic = /\p{Script=Arabic}/u;
    for (const title of h1s(md).slice(1)) expect(title, title).toMatch(arabic);
    for (const [, title] of md.matchAll(/^:::part\{[^}]*title="([^"]*)"/gm)) expect(title, title).toMatch(arabic);
    expect(md.match(/^subtitle: "(.*)"$/m)?.[1]).toMatch(arabic);
    expect(md).not.toContain('\u0640');
  });

  it('write the Chinese edition without underscore emphasis', () => {
    const prose = stripFences(fullText.get('zh-Hans')!).replace(/`[^`]*`/g, 'x').replace(/\$[^$]*\$/g, 'x');
    expect(prose).not.toMatch(/(?<![A-Za-z0-9])_[^_\s]+_(?![A-Za-z0-9])/);
    expect(h1s(fullText.get('zh-Hans')!).length).toBeGreaterThanOrEqual(18);
  });

  it('write the Japanese edition without underscore emphasis and with Japanese chapter headings', () => {
    const md = fullText.get('ja')!;
    const prose = stripFences(md).replace(/`[^`]*`/g, 'x').replace(/\$[^$]*\$/g, 'x');
    expect(prose).not.toMatch(/(?<![A-Za-z0-9])_[^_\s]+_(?![A-Za-z0-9])/);
    for (const title of h1s(md).slice(1)) {
      if (title !== 'Sandbox') expect(title, title).toMatch(/[぀-ヿ一-鿿]/);
    }
  });
});
