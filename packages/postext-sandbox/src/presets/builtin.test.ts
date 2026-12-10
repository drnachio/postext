import { describe, expect, it } from 'vitest';
import type { PostextConfig } from 'postext';
import {
  BUILTIN_PRESET_LOCALES,
  createPostextGuidePreset,
  isScriptGuideEdition,
  loadPostextGuide,
  pristineGuideFollowsViewer,
} from './builtin.js';
import { localeShortTag } from './localeNames.js';
import { coverSlotTexts } from '../cover/coverText.js';

const preset = (extra: Partial<Parameters<typeof createPostextGuidePreset>[0]> = {}) =>
  createPostextGuidePreset({ name: 'The Postext guide', ...extra });

const svgFileIds = (resources: { kind: string; svg?: { fileId: string } }[]) =>
  resources.filter((r) => r.kind === 'svg').map((r) => r.svg!.fileId);

const designJson = (config: PostextConfig): string => {
  const { customFonts: _fonts, ...design } = config;
  void _fonts;
  return JSON.stringify(design);
};

describe('the built-in guide in twelve languages from a single .postext bundle', () => {
  it('lists Spanish, Catalan, English, Arabic, Simplified Chinese, Japanese, Brazilian Portuguese, French, German, Italian, Greek and Russian, shown as ES, CA, EN, ع, 简, 日, PT, FR, DE, IT, EL and RU', () => {
    const { summary } = preset();
    expect(summary.locales).toEqual(['es', 'ca', 'en', 'ar', 'zh-Hans', 'ja', 'pt-BR', 'fr', 'de', 'it', 'el', 'ru']);
    expect([...BUILTIN_PRESET_LOCALES]).toEqual(summary.locales);
    expect(localeShortTag('zh-Hans', summary.locales!)).toEqual({ text: '简', lang: 'zh-Hans' });
    expect(localeShortTag('ar', summary.locales!)).toEqual({ text: 'ع', lang: 'ar' });
    expect(localeShortTag('ja', summary.locales!)).toEqual({ text: '日', lang: 'ja' });
    expect(localeShortTag('es', summary.locales!).text).toBe('es');
    expect(localeShortTag('ca', summary.locales!).text).toBe('ca');
    expect(localeShortTag('pt-BR', summary.locales!).text).toBe('pt');
    expect(localeShortTag('fr', summary.locales!).text).toBe('fr');
    expect(localeShortTag('de', summary.locales!).text).toBe('de');
    expect(localeShortTag('it', summary.locales!).text).toBe('it');
    expect(localeShortTag('el', summary.locales!).text).toBe('el');
    expect(localeShortTag('ru', summary.locales!).text).toBe('ru');
  });

  it('loads the Greek edition for any Greek tag, hyphenated in Greek, in faces with Greek letters', async () => {
    for (const tag of ['el', 'el-GR', 'el_CY']) {
      const loaded = await preset().load(tag);
      expect(loaded.locale).toBe('el');
      expect(loaded.config.locale).toBe('el');
      expect(loaded.config.bodyText?.hyphenation?.locale).toBe('el');
      expect(loaded.config.bodyText?.fontFamily).toBe('Literata');
      expect(loaded.config.headings?.fontFamily).toBe('Noto Serif Display');
      expect(loaded.config.headings?.levels?.find((l) => l.level === 2)?.fontFamily).toBe('Commissioner');
      expect(loaded.config.captionStyle?.fontFamily).toBe('Inter');
      expect(designJson(loaded.config)).not.toMatch(/"(Lora|Geist|Geist Mono|Bricolage Grotesque)"/);
      expect(loaded.config.resourceTypes?.map((t) => t.captionPrefix)).toEqual(['Σχήμα', 'Πίνακας', 'Βίντεο']);
      expect(svgFileIds(loaded.resources).some((id) => id.includes('resources-el-'))).toBe(true);
      const showreel = loaded.resources.find((r) => r.kind === 'video')!;
      expect(showreel.video?.url).toContain('/showreel/v1/en/');
    }
  });

  it('loads the Russian edition for any Russian tag, hyphenated in Russian, in faces with Cyrillic letters', async () => {
    for (const tag of ['ru', 'ru-RU', 'ru_KZ']) {
      const loaded = await preset().load(tag);
      expect(loaded.locale).toBe('ru');
      expect(loaded.config.locale).toBe('ru');
      expect(loaded.config.bodyText?.hyphenation?.locale).toBe('ru');
      expect(loaded.config.bodyText?.fontFamily).toBe('Literata');
      expect(loaded.config.headings?.fontFamily).toBe('Noto Serif Display');
      expect(loaded.config.headings?.levels?.find((l) => l.level === 2)?.fontFamily).toBe('Commissioner');
      expect(loaded.config.captionStyle?.fontFamily).toBe('Inter');
      expect(designJson(loaded.config)).not.toMatch(/"(Lora|Geist|Geist Mono|Bricolage Grotesque)"/);
      expect(loaded.config.resourceTypes?.map((t) => t.captionPrefix)).toEqual(['Рисунок', 'Таблица', 'Видео']);
      expect(svgFileIds(loaded.resources).some((id) => id.includes('resources-ru-'))).toBe(true);
      const showreel = loaded.resources.find((r) => r.kind === 'video')!;
      expect(showreel.video?.url).toContain('/showreel/v1/en/');
    }
  });

  it('loads the Brazilian Portuguese edition for any Portuguese tag, hyphenated in Portuguese, with its own figures', async () => {
    for (const tag of ['pt-BR', 'pt', 'pt-PT', 'pt_br']) {
      const loaded = await preset().load(tag);
      expect(loaded.locale).toBe('pt-BR');
      expect(loaded.config.locale).toBe('pt-BR');
      expect(loaded.config.bodyText?.hyphenation?.locale).toBe('pt');
      expect(loaded.config.bodyText?.fontFamily).toBe('Lora');
      expect(loaded.config.resourceTypes?.map((t) => t.captionPrefix)).toEqual(['Figura', 'Tabela', 'Vídeo']);
      expect(svgFileIds(loaded.resources).some((id) => id.includes('resources-pt-br-'))).toBe(true);
      const showreel = loaded.resources.find((r) => r.kind === 'video')!;
      expect(showreel.video?.url).toContain('/showreel/v1/pt/');
    }
  });

  it('plays the French, German and Italian cuts in their editions', async () => {
    for (const [tag, cut] of [['fr', 'fr'], ['de', 'de'], ['it', 'it']] as const) {
      const loaded = await preset().load(tag);
      const showreel = loaded.resources.find((r) => r.kind === 'video')!;
      expect(showreel.video?.url).toContain(`/showreel/v1/${cut}/`);
    }
  });

  it('loads the Catalan edition, hyphenated in Catalan, with its own figures', async () => {
    const loaded = await preset().load('ca-ES');
    expect(loaded.locale).toBe('ca');
    expect(loaded.config.locale).toBe('ca');
    expect(loaded.config.bodyText?.hyphenation?.locale).toBe('ca');
    expect(svgFileIds(loaded.resources).some((id) => id.includes('resources-ca-'))).toBe(true);
  });

  it('loads the Arabic edition for any Arabic tag, right to left in Arabic faces, with its own figures', async () => {
    for (const tag of ['ar', 'ar-EG', 'ar_MA']) {
      const loaded = await preset().load(tag);
      expect(loaded.locale).toBe('ar');
      const config = loaded.config;
      expect(config.locale).toBe('ar');
      expect(config.direction).toBeUndefined();
      expect(config.page?.binding).toBeUndefined();
      expect(config.bodyText?.fontFamily).toBe('Amiri');
      expect(config.headings?.fontFamily).toBe('Noto Kufi Arabic');
      expect(config.captionStyle?.fontFamily).toBe('IBM Plex Sans Arabic');
      expect(config.bodyText?.hyphenation?.enabled).toBe(false);
      expect(config.bodyText?.kashida).toBe('auto');
      expect(config.resourceTypes?.map((t) => t.captionPrefix)).toEqual(['شكل', 'جدول', 'فيديو']);
      expect(svgFileIds(loaded.resources).some((id) => id.includes('resources-ar-'))).toBe(true);
      expect(loaded.chapters[0]!.markdown).toMatch(/\p{Script=Arabic}/u);
    }
  });

  it('sets no tracking, capitals or Latin-only face where the Arabic design prints Arabic', async () => {
    const { config } = await loadPostextGuide('ar');
    const json = designJson(config);
    expect(json).not.toContain('"letterSpacing":{"value":1');
    expect(json).not.toContain('uppercase');
    for (const face of ['Lora', 'Geist', 'Bricolage Grotesque']) {
      expect(json, face).not.toContain(`"${face}"`);
    }
  });

  it('loads the Chinese edition for any Chinese tag, vertical in Chinese faces, with its own figures', async () => {
    for (const tag of ['zh-Hans', 'zh', 'zh-CN', 'zh-TW']) {
      const loaded = await preset().load(tag);
      expect(loaded.locale).toBe('zh-Hans');
      expect(loaded.config.locale).toBe('zh-Hans');
      expect(loaded.config.layout?.writingMode).toBe('vertical-rl');
      expect(loaded.config.bodyText?.fontFamily).toBe('Noto Serif SC');
      expect(loaded.config.headings?.fontFamily).toBe('Noto Sans SC');
      expect(loaded.config.resourceTypes?.map((t) => t.captionPrefix)).toEqual(['图', '表', '视频']);
      expect(svgFileIds(loaded.resources).some((id) => id.includes('resources-zh-hans-'))).toBe(true);
      expect(loaded.resources.filter((r) => r.id !== 'guide-cover').every((r) => r.placement?.span !== 'page')).toBe(true);
    }
  });

  it('loads the Japanese edition for any Japanese tag, vertical in Japanese faces, with its own figures', async () => {
    for (const tag of ['ja', 'ja-JP', 'ja_jp']) {
      const loaded = await preset().load(tag);
      expect(loaded.locale).toBe('ja');
      const config = loaded.config;
      expect(config.locale).toBe('ja');
      expect(config.layout?.writingMode).toBe('vertical-rl');
      expect(config.page?.binding).toBeUndefined();
      expect(config.cjk?.region).toBeUndefined();
      expect(config.bodyText?.fontFamily).toBe('Noto Serif JP');
      expect(config.headings?.fontFamily).toBe('Noto Sans JP');
      expect(config.headings?.levels?.find((l) => l.level === 1)?.numberingTemplate).toBe('第{1:一}章');
      expect(config.resourceTypes?.map((t) => t.captionPrefix)).toEqual(['図', '表', '動画']);
      expect(svgFileIds(loaded.resources).some((id) => id.includes('resources-ja-'))).toBe(true);
      expect(loaded.resources.filter((r) => r.id !== 'guide-cover').every((r) => r.placement?.span !== 'page')).toBe(true);
    }
  });

  it('sets no Chinese, Latin-only or Arabic face where the Japanese design prints Japanese', async () => {
    const { config } = await loadPostextGuide('ja');
    const json = designJson(config);
    for (const face of ['Lora', 'Geist', 'Bricolage Grotesque', 'Noto Serif SC', 'Noto Sans SC', 'Amiri']) {
      expect(json, face).not.toContain(`"${face}"`);
    }
    expect(json).not.toContain('uppercase');
  });

  it('keeps the English and Spanish editions and their localised assets', async () => {
    const en = await preset().load('en');
    const es = await preset().load('es-ES');
    expect(en.locale).toBe('en');
    expect(es.locale).toBe('es');
    expect(en.config.locale).toBe('en-us');
    expect(es.config.locale).toBe('es');
    expect(svgFileIds(en.resources).some((id) => id.includes('resources-en-'))).toBe(true);
    expect(svgFileIds(es.resources).some((id) => id.includes('resources-es-'))).toBe(true);
    expect(en.chapters.length).toBe(es.chapters.length);
  });

  it('cuts every edition into the same twenty-one chapters', async () => {
    const counts = await Promise.all(
      BUILTIN_PRESET_LOCALES.map(async (l) => (await preset().load(l)).chapters.length),
    );
    expect(counts).toEqual(Array(12).fill(21));
  });

  it('supports custom host markdownOverride without guide coverMarkdown', async () => {
    const custom = await preset({ markdownOverride: '# Mine\n\nText.' }).load('zh-Hans');
    expect(custom.chapters[0]!.markdown).toContain('# Mine');
    expect(custom.coverMarkdown).toBeUndefined();
  });

  it('sets the Chinese, Arabic and Japanese editions in their own design even under a host config', async () => {
    const host: PostextConfig = { bodyText: { fontFamily: 'Host Serif' } };
    expect((await preset({ configOverride: host }).load('en')).config).toBe(host);
    const zh = await preset({ configOverride: host }).load('zh-Hans');
    expect(zh.config.bodyText?.fontFamily).toBe('Noto Serif SC');
    const ar = await preset({ configOverride: host }).load('ar');
    expect(ar.config.bodyText?.fontFamily).toBe('Amiri');
    const ja = await preset({ configOverride: host }).load('ja');
    expect(ja.config.bodyText?.fontFamily).toBe('Noto Serif JP');
  });

  it('opens every edition with a spine line of its own beside the back cover', async () => {
    const lines = new Set<string>();
    for (const locale of BUILTIN_PRESET_LOCALES) {
      const { coverMarkdown } = await preset().load(locale);
      const texts = coverSlotTexts(coverMarkdown);
      expect(Object.keys(texts).sort(), locale).toEqual(['back', 'spine']);
      const spine = /^:::paragraphs\{style="cover-spine"\}\n(Postext[^\n]+)\n:::$/.exec(texts.spine!);
      expect(spine, locale).not.toBeNull();
      expect(spine![1]).toContain('MIT');
      lines.add(spine![1]!);
    }
    expect(lines.size).toBe(BUILTIN_PRESET_LOCALES.length);
  });

  it('has a deterministic fingerprint derived from the single .postext archive', async () => {
    const a = await preset().fingerprint!();
    const b = await preset().fingerprint!();
    expect(a).toMatch(/^builtin-[0-9a-f]{8}$/);
    expect(a).toBe(b);
  });
});

describe('pristine guide locale-following rules', () => {
  it('identifies the script-specific editions', () => {
    expect(isScriptGuideEdition('zh-Hans')).toBe(true);
    expect(isScriptGuideEdition('zh-CN')).toBe(true);
    expect(isScriptGuideEdition('ar')).toBe(true);
    expect(isScriptGuideEdition('ja')).toBe(true);
    expect(isScriptGuideEdition('en')).toBe(false);
    expect(isScriptGuideEdition('es')).toBe(false);
    expect(isScriptGuideEdition(null)).toBe(false);
  });

  it('lets an untouched Latin/Greek/Russian guide follow the interface', () => {
    expect(pristineGuideFollowsViewer('en', 'zh-Hans', 'en')).toBe(true);
    expect(pristineGuideFollowsViewer('es', 'zh-Hans', null)).toBe(true);
    expect(pristineGuideFollowsViewer('en', 'es', 'en')).toBe(true);
    expect(pristineGuideFollowsViewer('pt-BR', 'en', 'en')).toBe(true);
    expect(pristineGuideFollowsViewer('pt-BR', 'es', null)).toBe(true);
    expect(pristineGuideFollowsViewer('es', 'es-ES', 'es')).toBe(false);
    expect(pristineGuideFollowsViewer('en', 'en-US', 'en')).toBe(false);
    expect(pristineGuideFollowsViewer('pt-BR', 'pt-BR', 'pt-BR')).toBe(false);
  });

  it('keeps Chinese, Arabic and Japanese editions opened on purpose from another interface', () => {
    for (const edition of ['zh-Hans', 'ar', 'ja'] as const) {
      expect(pristineGuideFollowsViewer(edition, 'en', 'en')).toBe(false);
      expect(pristineGuideFollowsViewer(edition, 'es', null)).toBe(false);
      // Already matching the interface stays.
      expect(pristineGuideFollowsViewer(edition, edition, 'en')).toBe(false);
      // Opened from its own interface follows the next interface.
      expect(pristineGuideFollowsViewer(edition, 'en', edition)).toBe(true);
      expect(pristineGuideFollowsViewer(edition, 'es', edition)).toBe(true);
    }
    expect(pristineGuideFollowsViewer('zh-Hans', 'es', 'zh')).toBe(true);
    expect(pristineGuideFollowsViewer('ar', 'zh-Hans', 'ar-EG')).toBe(true);
    expect(pristineGuideFollowsViewer('ja', 'ar', 'ja-JP')).toBe(true);
  });
});
