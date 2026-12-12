// Glossaries (#1961): how uses read and lists are set.

import type { GlossaryConfig, ResolvedGlossaryConfig } from '../../types/structure/glossary.js';

export const DEFAULT_GLOSSARY_CONFIG: ResolvedGlossaryConfig = {
  firstUse: { scope: 'book', form: 'long-short', italic: false },
  link: 'first',
  onlyUsed: true,
  separator: ' ',
  pagesSeparator: ', ',
  boldHeadword: true,
  lists: {},
};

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
  return Object.keys(out).length > 0 ? out : undefined;
}
