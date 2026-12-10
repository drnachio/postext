import { describe, expect, it } from 'vitest';
import { DEFAULT_LABELS } from '../types/defaultLabels.js';
import { loadedSandboxLabels, loadSandboxLabels, sandboxLabelLocale, SANDBOX_LABEL_LOCALES } from './index.js';

describe('Sandbox interface languages (#1938)', () => {
  it('lists English and the eleven packs', () => {
    expect(SANDBOX_LABEL_LOCALES).toEqual(['en', 'es', 'ca', 'zh-Hans', 'ja', 'ar', 'pt-BR', 'fr', 'de', 'it', 'el', 'ru']);
  });

  it('picks the pack of a tag, then of its language, then English', () => {
    expect(sandboxLabelLocale(undefined)).toBe('en');
    expect(sandboxLabelLocale('')).toBe('en');
    expect(sandboxLabelLocale('en-GB')).toBe('en');
    expect(sandboxLabelLocale('pt')).toBe('pt-BR');
    expect(sandboxLabelLocale('pt-PT')).toBe('pt-BR');
    expect(sandboxLabelLocale('PT_br')).toBe('pt-BR');
    expect(sandboxLabelLocale('zh')).toBe('zh-Hans');
    expect(sandboxLabelLocale('zh-TW')).toBe('zh-Hans');
    expect(sandboxLabelLocale('es-MX')).toBe('es');
    expect(sandboxLabelLocale('nl')).toBe('en');
  });

  it('loads a pack once, with every label', async () => {
    expect(loadedSandboxLabels('en')).toBe(DEFAULT_LABELS);
    expect(loadedSandboxLabels('pt-BR')).toBeUndefined();
    const pt = await loadSandboxLabels('pt');
    expect(Object.keys(pt).sort()).toEqual(Object.keys(DEFAULT_LABELS).sort());
    expect(pt.previewMode).toBe('Modo de visualização');
    expect(loadedSandboxLabels('pt-BR')).toBe(pt);
    expect(await loadSandboxLabels('pt-BR')).toBe(pt);
  });
});
