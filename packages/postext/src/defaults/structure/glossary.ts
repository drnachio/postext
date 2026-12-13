// Glossaries (#1961): how uses read and lists are set.

import type { GlossaryConfig, GlossaryMarginConfig, ResolvedGlossaryConfig, ResolvedGlossaryMarginConfig } from '../../types/structure/glossary.js';

export const DEFAULT_GLOSSARY_CONFIG: ResolvedGlossaryConfig = {
  firstUse: { scope: 'book', form: 'long-short', italic: false },
  link: 'first',
  onlyUsed: true,
  separator: ' ',
  pagesSeparator: ', ',
  boldHeadword: true,
  lists: {},
};

/** The margin definitions' defaults (#1989): off. */
export const DEFAULT_GLOSSARY_MARGIN_CONFIG: ResolvedGlossaryMarginConfig = {
  enabled: false,
  use: 'first',
  side: 'outer',
  headword: true,
  gap: { value: 4, unit: 'mm' },
  spacing: { value: 0.5, unit: 'em' },
  maxLines: 8,
  fallback: 'footnote',
};

export function resolveGlossaryMarginConfig(config: GlossaryMarginConfig | undefined): ResolvedGlossaryMarginConfig {
  const d = DEFAULT_GLOSSARY_MARGIN_CONFIG;
  const lines = config?.maxLines;
  return {
    enabled: config?.enabled ?? d.enabled,
    use: config?.use ?? d.use,
    side: config?.side ?? d.side,
    ...(config?.paragraphStyle ? { paragraphStyle: config.paragraphStyle } : {}),
    headword: config?.headword ?? d.headword,
    gap: config?.gap ?? d.gap,
    ...(config?.width ? { width: config.width } : {}),
    spacing: config?.spacing ?? d.spacing,
    maxLines: lines !== undefined && Number.isFinite(lines) && lines >= 1 ? Math.floor(lines) : d.maxLines,
    fallback: config?.fallback ?? d.fallback,
  };
}

/** The margin settings that differ from the defaults. */
function stripMarginDefaults(config: GlossaryMarginConfig | undefined): GlossaryMarginConfig | undefined {
  if (!config) return undefined;
  const d = DEFAULT_GLOSSARY_MARGIN_CONFIG;
  const out: GlossaryMarginConfig = {};
  const same = (a: unknown, b: unknown): boolean => JSON.stringify(a) === JSON.stringify(b);
  if (config.enabled !== undefined && config.enabled !== d.enabled) out.enabled = config.enabled;
  if (config.use !== undefined && config.use !== d.use) out.use = config.use;
  if (config.side !== undefined && config.side !== d.side) out.side = config.side;
  if (config.paragraphStyle) out.paragraphStyle = config.paragraphStyle;
  if (config.headword !== undefined && config.headword !== d.headword) out.headword = config.headword;
  if (config.gap !== undefined && !same(config.gap, d.gap)) out.gap = config.gap;
  if (config.width !== undefined) out.width = config.width;
  if (config.spacing !== undefined && !same(config.spacing, d.spacing)) out.spacing = config.spacing;
  if (config.maxLines !== undefined && config.maxLines !== d.maxLines) out.maxLines = config.maxLines;
  if (config.fallback !== undefined && config.fallback !== d.fallback) out.fallback = config.fallback;
  return Object.keys(out).length > 0 ? out : undefined;
}

export function resolveGlossaryConfig(config: GlossaryConfig | undefined): ResolvedGlossaryConfig {
  const d = DEFAULT_GLOSSARY_CONFIG;
  return {
    firstUse: {
      scope: config?.firstUse?.scope ?? d.firstUse.scope,
      form: config?.firstUse?.form ?? d.firstUse.form,
      italic: config?.firstUse?.italic ?? d.firstUse.italic,
    },
    link: config?.link ?? d.link,
    onlyUsed: config?.onlyUsed ?? d.onlyUsed,
    separator: config?.separator ?? d.separator,
    pagesSeparator: config?.pagesSeparator ?? d.pagesSeparator,
    ...(config?.paragraphStyle ? { paragraphStyle: config.paragraphStyle } : {}),
    boldHeadword: config?.boldHeadword ?? d.boldHeadword,
    lists: { ...(config?.lists ?? {}) },
    ...(config?.margin ? { margin: resolveGlossaryMarginConfig(config.margin) } : {}),
    ...(config?.checks ? { checks: { unmarkedUse: config.checks.unmarkedUse === true } } : {}),
  };
}

/** The settings that differ from the defaults; undefined when none does. */
export function stripGlossaryDefaults(config: GlossaryConfig | undefined): GlossaryConfig | undefined {
  if (!config) return undefined;
  const d = DEFAULT_GLOSSARY_CONFIG;
  const out: GlossaryConfig = {};
  const firstUse: NonNullable<GlossaryConfig['firstUse']> = {};
  if (config.firstUse?.scope !== undefined && config.firstUse.scope !== d.firstUse.scope) firstUse.scope = config.firstUse.scope;
  if (config.firstUse?.form !== undefined && config.firstUse.form !== d.firstUse.form) firstUse.form = config.firstUse.form;
  if (config.firstUse?.italic !== undefined && config.firstUse.italic !== d.firstUse.italic) firstUse.italic = config.firstUse.italic;
  if (Object.keys(firstUse).length > 0) out.firstUse = firstUse;
  if (config.link !== undefined && config.link !== d.link) out.link = config.link;
  if (config.onlyUsed !== undefined && config.onlyUsed !== d.onlyUsed) out.onlyUsed = config.onlyUsed;
  if (config.separator !== undefined && config.separator !== d.separator) out.separator = config.separator;
  if (config.pagesSeparator !== undefined && config.pagesSeparator !== d.pagesSeparator) out.pagesSeparator = config.pagesSeparator;
  if (config.paragraphStyle) out.paragraphStyle = config.paragraphStyle;
  if (config.boldHeadword !== undefined && config.boldHeadword !== d.boldHeadword) out.boldHeadword = config.boldHeadword;
  if (config.lists && Object.keys(config.lists).length > 0) out.lists = config.lists;
  const margin = stripMarginDefaults(config.margin);
  if (margin) out.margin = margin;
  if (config.checks?.unmarkedUse === true) out.checks = { unmarkedUse: true };
  return Object.keys(out).length > 0 ? out : undefined;
}
