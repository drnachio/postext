/**
 * The Sandbox interface in the languages of postext.dev (#1938): a pack per
 * language, loaded on demand, so `<PostextSandbox locale="pt-BR" />` comes
 * up in Portuguese in any app. English is the built-in default.
 *
 * The packs are written from the site's messages
 * (`pnpm --filter web sandbox:labels`); each one is also an entry point of
 * its own (`postext-sandbox/labels/pt-BR`) for an app that wants it bundled
 * with the page instead of fetched.
 */
import type { SandboxLabels } from '../types/labels.js';
import { DEFAULT_LABELS } from '../types/defaultLabels.js';

const LOADERS = {
  es: () => import('./locales/es.js'),
  ca: () => import('./locales/ca.js'),
  'zh-Hans': () => import('./locales/zh-Hans.js'),
  ja: () => import('./locales/ja.js'),
  ar: () => import('./locales/ar.js'),
  'pt-BR': () => import('./locales/pt-BR.js'),
  fr: () => import('./locales/fr.js'),
  de: () => import('./locales/de.js'),
  it: () => import('./locales/it.js'),
  el: () => import('./locales/el.js'),
  ru: () => import('./locales/ru.js'),
} satisfies Record<string, () => Promise<{ default: SandboxLabels }>>;

export type SandboxLabelLocale = 'en' | keyof typeof LOADERS;

/** Every language the Sandbox interface is written in, English first. */
export const SANDBOX_LABEL_LOCALES: readonly SandboxLabelLocale[] = ['en', ...(Object.keys(LOADERS) as (keyof typeof LOADERS)[])];

/**
 * The interface language for a BCP 47 tag: the pack of the same tag, else of
 * the same language (`pt` and `pt-PT` → `pt-BR`, `zh` and `zh-TW` →
 * `zh-Hans`, `es-MX` → `es`), else English.
 */
export function sandboxLabelLocale(locale: string | null | undefined): SandboxLabelLocale {
  if (!locale) return 'en';
  const tag = locale.trim().replace(/_/g, '-').toLowerCase();
  const packs = Object.keys(LOADERS) as (keyof typeof LOADERS)[];
  const exact = packs.find((p) => p.toLowerCase() === tag);
  if (exact) return exact;
  const language = tag.split('-')[0];
  return packs.find((p) => p.split('-')[0]!.toLowerCase() === language) ?? 'en';
}

const loaded = new Map<SandboxLabelLocale, SandboxLabels>([['en', DEFAULT_LABELS]]);

/** The labels of a language when they are already loaded (English always is). */
export function loadedSandboxLabels(locale: string | null | undefined): SandboxLabels | undefined {
  return loaded.get(sandboxLabelLocale(locale));
}

/**
 * Every label of the Sandbox interface in a language (see
 * `sandboxLabelLocale`), to pass as `labels` whole or with a few strings
 * changed: `{ ...(await loadSandboxLabels('pt-BR')), canvas: 'Tela' }`.
 */
export async function loadSandboxLabels(locale: string | null | undefined): Promise<SandboxLabels> {
  const pack = sandboxLabelLocale(locale);
  const ready = loaded.get(pack);
  if (ready) return ready;
  const labels = (await LOADERS[pack as keyof typeof LOADERS]()).default;
  loaded.set(pack, labels);
  return labels;
}
