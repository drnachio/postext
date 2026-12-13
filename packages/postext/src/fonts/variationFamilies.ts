// Variable fonts set at chosen axis values (#2015). A configuration's
// `fontVariations` names families that set a variable font at a named
// instance and axis values; the styles use those names as they use any
// family. Before anything reads the configuration, every family a style
// names that is one of them is written as a *variation family* of its base
// family (`Roboto Flex@#Condensed+wdth=75`, see `figureStyle.ts`), so the
// font strings, the cache keys and the measurements carry the axes as they
// carry a feature family's figures, and every host sets them:
//
// - a canvas declares the base family's files under that name with the
//   `variationSettings` descriptor (Chrome applies it to canvas text,
//   measured and painted, over the weight and the optical size);
// - the font-file measurer shapes the face at those axes;
// - HTML writes the base family with `font-variation-settings`;
// - the PDF embeds a static instance of the font at the weight, the size
//   (`opsz`) and the axes (postext-pdf `instanceFont`).
//
// A named instance is read from the font's `fvar` table, so it is known
// once a host has the file's bytes (`noteFontInstances`): until then the
// family is set at its explicit axes only.

import type { FontVariationFamily, PostextConfig } from '../types.js';
import { featureFamilyParts, fontVariationSettings, writeFeatureFamily, type FontAxisValue } from './figureStyle.js';
import { namedInstances } from '../shaping/fontTables.js';

/** Config keys naming a font family (as `usage.ts` reads them). */
const FONT_FAMILY_KEY = /^(?:f|[a-z]\w*F)ontFamily$/;

function unquote(family: string): string {
  const f = family.trim();
  return f.length >= 2 && (f[0] === '"' || f[0] === "'") && f[f.length - 1] === f[0] ? f.slice(1, -1).trim() : f;
}

/** The variation family a `fontVariations` entry names: its base family
 *  with its instance and axes, or undefined for an entry that names no
 *  family. */
export function variationFamilyOf(entry: FontVariationFamily): string | undefined {
  const base = unquote(entry.family ?? '');
  if (!base || !entry.name?.trim()) return undefined;
  const axes: FontAxisValue[] = Object.entries(entry.axes ?? {}).filter(([, v]) => typeof v === 'number' && Number.isFinite(v));
  return writeFeatureFamily(base, [], axes, entry.instance?.trim() || undefined);
}

/** The variation family each `fontVariations` name stands for, by the
 *  name in lower case. */
function aliasMap(config: PostextConfig): Map<string, string> {
  const out = new Map<string, string>();
  for (const entry of config.fontVariations ?? []) {
    if (!entry || typeof entry !== 'object') continue;
    const family = variationFamilyOf(entry);
    if (family) out.set(entry.name.trim().toLowerCase(), family);
  }
  return out;
}

/** A CSS family list with each family that is a `fontVariations` name
 *  written as its variation family; the list as it is when none is. */
function rewriteList(value: string, aliases: ReadonlyMap<string, string>): string {
  if (!value.includes(',')) return aliases.get(unquote(value).toLowerCase()) ?? value;
  let changed = false;
  const parts = value.split(',').map((part) => {
    const found = aliases.get(unquote(part).toLowerCase());
    if (found === undefined) return part;
    changed = true;
    return `"${found}"`;
  });
  return changed ? parts.join(',').trim() : value;
}

function rewrite(node: unknown, aliases: ReadonlyMap<string, string>, depth: number): unknown {
  if (depth > 24 || !node || typeof node !== 'object') return node;
  if (Array.isArray(node)) {
    let changed = false;
    const out = node.map((item) => {
      const next = rewrite(item, aliases, depth + 1);
      if (next !== item) changed = true;
      return next;
    });
    return changed ? out : node;
  }
  let out: Record<string, unknown> | undefined;
  for (const [key, value] of Object.entries(node as Record<string, unknown>)) {
    let next = value;
    if (typeof value === 'string') {
      if (FONT_FAMILY_KEY.test(key) || key === 'symbolFont') next = rewriteList(value, aliases);
    } else if (key !== 'fontVariations' && key !== 'customFonts') {
      next = rewrite(value, aliases, depth + 1);
    }
    if (next !== value) {
      out ??= { ...(node as Record<string, unknown>) };
      out[key] = next;
    }
  }
  return out ?? node;
}

const rewritten = new WeakMap<PostextConfig, PostextConfig>();

/**
 * `config` with every family a setting names that is a `fontVariations`
 * name written as its variation family (#2015): what the resolver, the
 * font usage and the hosts read. The same object when it names none; one
 * rewrite per configuration object.
 */
export function withFontVariations<T extends PostextConfig | undefined>(config: T): T {
  if (!config || !Array.isArray(config.fontVariations) || config.fontVariations.length === 0) return config;
  const known = rewritten.get(config);
  if (known) return known as T;
  const aliases = aliasMap(config);
  const out = aliases.size > 0 ? (rewrite(config, aliases, 0) as PostextConfig) : config;
  rewritten.set(config, out);
  if (out !== config) rewritten.set(out, out);
  return out as T;
}

// ---------------------------------------------------------------------------
// Named instances, read from the files
// ---------------------------------------------------------------------------

/** Each family's named instances, by base family and instance name, both
 *  in lower case. */
const instances = new Map<string, Map<string, Record<string, number>>>();

/** The axes a named instance sets: all of its coordinates but the weight
 *  and the optical size, which follow the text. */
const FOLLOWS_TEXT = new Set(['wght', 'opsz']);

/**
 * Note the named instances of `bytes`, a file of `family` (the base family
 * of a variation family), so the variation families that name one are set
 * at it. A host calls it when it has a face's file in hand; the measurer
 * and the PDF read the file themselves. A file with no `fvar` table notes
 * nothing.
 */
export function noteFontInstances(family: string, bytes: Uint8Array): void {
  const key = unquote(featureFamilyParts(family).family).toLowerCase();
  let byName = instances.get(key);
  for (const instance of namedInstances(bytes)) {
    if (!byName) instances.set(key, (byName = new Map()));
    const name = instance.name.trim().toLowerCase();
    if (!byName.has(name)) byName.set(name, instance.coordinates);
  }
}

/** Whether the instance `family` names is known (or it names none). */
export function knowsFontInstance(family: string): boolean {
  const parts = featureFamilyParts(family);
  if (!parts.instance) return true;
  return instances.get(unquote(parts.family).toLowerCase())?.has(parts.instance.toLowerCase()) ?? false;
}

/**
 * The axis values a variation family sets its files at: its named
 * instance's (when its file was noted, {@link noteFontInstances}), but the
 * weight and the optical size, then its own axes over them; by tag in
 * alphabetical order. Empty for a plain family.
 */
export function familyAxes(family: string): FontAxisValue[] {
  const parts = featureFamilyParts(family);
  if (parts.axes.length === 0 && !parts.instance) return [];
  const byTag = new Map<string, number>();
  if (parts.instance) {
    const coords = instances.get(unquote(parts.family).toLowerCase())?.get(parts.instance.toLowerCase());
    for (const [tag, value] of Object.entries(coords ?? {})) if (!FOLLOWS_TEXT.has(tag)) byTag.set(tag, value);
  }
  for (const [tag, value] of parts.axes) byTag.set(tag, value);
  return [...byTag.keys()].sort().map((tag) => [tag, byTag.get(tag)!] as const);
}

/** The `variationSettings` descriptor of a variation family's faces
 *  (`"wdth" 75`), or undefined for a family that sets no axis. */
export function familyVariationSettings(family: string): string | undefined {
  const axes = familyAxes(family);
  return axes.length > 0 ? fontVariationSettings(axes) : undefined;
}

/** The descriptors a feature or variation family's faces are declared
 *  with, over the base family's: its features and its axes. */
export function familyFaceSettings(family: string, featureSettings: string | undefined): { featureSettings?: string; variationSettings?: string } {
  const variationSettings = familyVariationSettings(family);
  return { ...(featureSettings ? { featureSettings } : {}), ...(variationSettings ? { variationSettings } : {}) };
}
