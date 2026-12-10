// Multi-locale config layering for the built-in guide: every edition shares
// `sharedConfig` from `postext-guide.postext`, Latin editions override only
// their language-specific fields, and script-specific editions override
// their faces, writing mode and script rules cleanly.

import { describe, expect, it } from 'vitest';
import { overridePaths } from 'postext';
import { BUILTIN_PRESET_LOCALES, createPostextGuidePreset } from '../presets/builtin.js';
import { editionOverride } from '../editions/configLayers.js';

const preset = createPostextGuidePreset({ name: 'Postext' });

const count = async (lang: string) => {
  const loaded = await preset.load(lang);
  expect(loaded.sharedConfig, lang).toBeDefined();
  return {
    own: overridePaths(editionOverride(loaded.sharedConfig!, loaded.config)).length,
    general: overridePaths(loaded.sharedConfig as unknown as Parameters<typeof overridePaths>[0]).length,
  };
};

describe('the edition layers of the built-in guide', () => {
  it('shares a common base across all twelve editions with compact per-locale overrides', async () => {
    const all = Object.fromEntries(
      await Promise.all(BUILTIN_PRESET_LOCALES.map(async (l) => [l, await count(l)] as const)),
    );
    expect(all.en!.general).toBeGreaterThan(50);
    // Base English edition adds minimal overrides over sharedConfig.
    expect(all.en!.own).toBeLessThan(all.es!.own);
    // Latin editions share typography and page geometry, overriding only wording/locale.
    for (const lang of ['es', 'ca', 'pt-BR', 'fr', 'de', 'it'] as const) {
      expect(all[lang]!.own, lang).toBeGreaterThan(0);
      expect(all[lang]!.own, lang).toBeLessThan(all.ar!.own);
    }
    // Script-specific editions override faces, direction/writing mode and script rules.
    for (const lang of ['el', 'ru', 'ar', 'zh-Hans', 'ja'] as const) {
      expect(all[lang]!.own, lang).toBeGreaterThan(all.es!.own);
    }
  });
});
