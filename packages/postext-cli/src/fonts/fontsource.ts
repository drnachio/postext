// Families fetched from Fontsource into the cache folder: their
// metadata, variants and downloads (#1276: split out of fonts.ts).
import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import { homedir } from 'node:os';
import { join } from 'node:path';
import { type FontVariantUse, cssWeightOrder, configFontFamilies, collectFontUsage, baseFontFamily, STANDARD_FONT_VARIANTS } from 'postext';
import { decompressWoff2 } from 'postext/shaping';
import type { Book } from '../input';
import { ensureDir } from '../io';

// ---------------------------------------------------------------------------
// Download cache (Google Fonts)
// ---------------------------------------------------------------------------

export function defaultCacheDir(): string {
  if (process.env.POSTEXT_CACHE_DIR) return process.env.POSTEXT_CACHE_DIR;
  if (process.platform === 'win32') return join(process.env.LOCALAPPDATA ?? join(homedir(), 'AppData', 'Local'), 'postext', 'cache');
  return join(process.env.XDG_CACHE_HOME ?? join(homedir(), '.cache'), 'postext');
}

export const slug = (family: string) => family.toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-|-$/g, '');
export const variantKey = (v: FontVariantUse) => `${v.weight}-${v.style}`;
export const variantFile = (v: FontVariantUse) => `${variantKey(v)}.ttf`;
export const variableFile = (style: 'normal' | 'italic') => `variable-${style}.ttf`;

export interface FamilyMeta {
  /** False when neither Google Fonts nor Fontsource has the family. */
  available: boolean;
  weights: number[];
  styles: ('normal' | 'italic')[];
  checkedAt: number;
  /** True when Fontsource ships a `@fontsource-variable` package for this
   *  family (#2393). */
  variable?: boolean;
  /** Default subset from Fontsource (`latin`, etc.). */
  defSubset?: string;
  /** The family's TrueType files by variant (`400-normal`), for a family
   *  Fontsource carries that Google Fonts does not (Commit Mono, FiraGO):
   *  downloaded from there (#689). */
  files?: Record<string, string>;
  /** Variant keys (`700-italic`) the remote service declined to supply
   *  (Google Fonts omitted them or answered 400; Fontsource answered 404),
   *  so subsequent runs do not retry them (#2155). */
  absent?: string[];
  /** The shape of this record: one written before newer fields were read
   *  is refreshed when online. */
  v?: number;
}

const META_VERSION = 3;

/** What the Fontsource API says of a family, as far as it is read. */
export interface FontsourceRecord {
  weights?: number[];
  styles?: string[];
  type?: string;
  defSubset?: string;
  variable?: boolean;
  variants?: Record<string, Record<string, Record<string, { url?: { ttf?: string } }>>>;
}

/** The TrueType file of each weight and style of a Fontsource record, in
 *  its default subset, by variant key (`400-normal`). */
export function fontsourceFiles(data: FontsourceRecord): Record<string, string> {
  const out: Record<string, string> = {};
  for (const [weight, styles] of Object.entries(data.variants ?? {})) {
    for (const [style, subsets] of Object.entries(styles ?? {})) {
      const subset = subsets?.[data.defSubset ?? 'latin'] ?? Object.values(subsets ?? {})[0];
      const url = subset?.url?.ttf;
      if (url && (style === 'normal' || style === 'italic')) out[`${weight}-${style}`] = url;
    }
  }
  return out;
}

/** How long "Google Fonts does not have it" is believed before asking again. */
const UNAVAILABLE_TTL_MS = 7 * 24 * 3600 * 1000;

export async function familyMeta(family: string, dir: string, offline: boolean): Promise<FamilyMeta | undefined> {
  const file = join(dir, 'meta.json');
  if (existsSync(file)) {
    try {
      const meta = JSON.parse(readFileSync(file, 'utf8')) as FamilyMeta;
      if (offline || (meta.v === META_VERSION && (meta.available || Date.now() - meta.checkedAt < UNAVAILABLE_TTL_MS))) return meta;
    } catch {
      // A broken file is fetched again.
    }
  }
  if (offline) return undefined;
  let meta: FamilyMeta;
  try {
    const res = await fetch(`https://api.fontsource.org/v1/fonts/${slug(family)}`);
    if (res.status === 404) meta = { available: false, weights: [], styles: [], checkedAt: Date.now(), v: META_VERSION };
    else if (!res.ok) return undefined;
    else {
      const data = (await res.json()) as FontsourceRecord;
      // Fontsource also lists families that are not on Google Fonts:
      // their files are its own.
      const files = data.type !== undefined && data.type !== 'google' ? fontsourceFiles(data) : undefined;
      meta = files && Object.keys(files).length === 0
        ? { available: false, weights: [], styles: [], checkedAt: Date.now(), v: META_VERSION }
        : {
            available: true,
            weights: (data.weights ?? []).filter((w) => typeof w === 'number'),
            styles: (data.styles ?? ['normal']).filter((s): s is 'normal' | 'italic' => s === 'normal' || s === 'italic'),
            checkedAt: Date.now(),
            ...(data.variable ? { variable: true } : {}),
            ...(data.defSubset ? { defSubset: data.defSubset } : {}),
            ...(files ? { files } : {}),
            v: META_VERSION,
          };
    }
  } catch {
    return undefined;
  }
  ensureDir(dir);
  writeFileSync(file, JSON.stringify(meta));
  return meta;
}

export function recordAbsent(dir: string, meta: FamilyMeta, variants: readonly FontVariantUse[]): void {
  if (variants.length === 0) return;
  const set = new Set(meta.absent ?? []);
  let changed = false;
  for (const v of variants) {
    const k = variantKey(v);
    if (!set.has(k)) { set.add(k); changed = true; }
  }
  if (!changed) return;
  meta.absent = [...set].sort();
  ensureDir(dir);
  writeFileSync(join(dir, 'meta.json'), JSON.stringify(meta));
}

function matchedAvailable(v: FontVariantUse, meta: FamilyMeta): FontVariantUse {
  const absent = meta.absent?.length ? new Set(meta.absent) : undefined;
  const allWeights = meta.weights.length > 0 ? meta.weights : [400];
  const forStyle = (s: 'normal' | 'italic') =>
    absent ? allWeights.filter((w) => !absent.has(`${w}-${s}`)) : allWeights;
  let style: 'normal' | 'italic' = meta.styles.includes(v.style) ? v.style : 'normal';
  let weights = forStyle(style);
  if (weights.length === 0 && style === 'italic') {
    style = 'normal';
    weights = forStyle('normal');
  }
  if (weights.length === 0) weights = allWeights;
  return { weight: cssWeightOrder(v.weight, weights)[0]!, style };
}

/** The files that answer `variants` in a family: for each, the weight CSS
 *  font matching settles on among those it ships (`cssWeightOrder`), in
 *  the style asked or its upright, each file once (a one-weight family
 *  answers its regular, its bold and their italics with one file). */
export function matchedVariants(variants: readonly FontVariantUse[], meta: FamilyMeta): FontVariantUse[] {
  const out = new Map<string, FontVariantUse>();
  for (const v of variants) {
    const matched = matchedAvailable(v, meta);
    const key = `${matched.weight}|${matched.style}`;
    if (!out.has(key)) out.set(key, matched);
  }
  return [...out.values()];
}

/** Download the variants of a Google family into `dir` (static TrueType
 *  files: the Google Fonts CSS API answers a client that is not a browser
 *  with whole `.ttf` instances, one per weight and style). Returns any
 *  requested variants the remote service does not ship (#2155). */
export async function download(family: string, variants: FontVariantUse[], dir: string, files?: Record<string, string>): Promise<FontVariantUse[]> {
  // A family Google Fonts does not have: Fontsource's own files.
  if (files) {
    ensureDir(dir);
    const unshipped: FontVariantUse[] = [];
    await Promise.all(variants.map(async (v) => {
      const src = files[variantKey(v)];
      const file = join(dir, variantFile(v));
      if (existsSync(file)) return;
      if (!src) { unshipped.push(v); return; }
      const font = await fetch(src);
      if (font.status === 404) { unshipped.push(v); return; }
      if (!font.ok) throw new Error(`Could not download ${src}: ${font.status}`);
      writeFileSync(file, new Uint8Array(await font.arrayBuffer()));
    }));
    return unshipped;
  }
  const tuples = [...new Set(variants.map((v) => `${v.style === 'italic' ? 1 : 0},${v.weight}`))].sort((a, b) => {
    const [ia, wa] = a.split(',').map(Number);
    const [ib, wb] = b.split(',').map(Number);
    return ia! - ib! || wa! - wb!;
  });
  const url = `https://fonts.googleapis.com/css2?family=${encodeURIComponent(family).replace(/%20/g, '+')}:ital,wght@${tuples.join(';')}`;
  const res = await fetch(url);
  // Google Fonts answers 400 when none of the requested weight/style tuples
  // exist in the family (e.g. 700 italic of Libre Caslon Text, #2155).
  if (res.status === 400) return [...variants];
  if (!res.ok) throw new Error(`Google Fonts answered ${res.status} for "${family}"`);
  const css = await res.text();
  ensureDir(dir);
  const faces = [...css.matchAll(/font-style:\s*(\w+);\s*font-weight:\s*(\d+);[^}]*?url\(([^)]+)\)/g)];
  const received = new Set<string>();
  await Promise.all(faces.map(async ([, style, weight, src]) => {
    const v: FontVariantUse = { weight: Number(weight), style: style === 'italic' ? 'italic' : 'normal' };
    received.add(variantKey(v));
    const file = join(dir, variantFile(v));
    if (existsSync(file)) return;
    const font = await fetch(src!);
    if (!font.ok) throw new Error(`Could not download ${src}: ${font.status}`);
    writeFileSync(file, new Uint8Array(await font.arrayBuffer()));
  }));
  return variants.filter((v) => !received.has(variantKey(v)));
}

/** Pick the variable WOFF2 URL for `subset` (e.g. `latin`) from a
 *  `@fontsource-variable` stylesheet, falling back to the last `@font-face`
 *  rule (Fontsource lists the default subset last). */
export function parseVariableSubsetUrl(css: string, cssUrl: string, subset = 'latin'): string | undefined {
  const urls: string[] = [];
  for (const m of css.matchAll(/@font-face\s*\{([^}]*)\}/g)) {
    const src = /url\(\s*['"]?([^'")\s]+)['"]?\s*\)/.exec(m[1]!);
    if (!src?.[1]) continue;
    try { urls.push(new URL(src[1], cssUrl).href); } catch { /* ignore malformed */ }
  }
  if (urls.length === 0) return undefined;
  const esc = subset.toLowerCase().replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
  const exact = new RegExp(`-${esc}-(?!ext-)`, 'i');
  return urls.find((u) => exact.test(u)) ?? urls[urls.length - 1];
}

/** Download the variable font of `family` in `style` from
 *  `@fontsource-variable` (`full.css`, else `wght.css`), decode WOFF2 to
 *  TrueType and save it to `dir/variable-<style>.ttf` (#2393). */
export async function downloadVariable(family: string, style: 'normal' | 'italic', dir: string, subset = 'latin'): Promise<boolean> {
  const pkg = `https://cdn.jsdelivr.net/npm/@fontsource-variable/${slug(family)}@5`;
  const it = style === 'italic' ? '-italic' : '';
  for (const cssUrl of [`${pkg}/full${it}.css`, `${pkg}/wght${it}.css`]) {
    const res = await fetch(cssUrl);
    if (!res.ok) continue;
    const fontUrl = parseVariableSubsetUrl(await res.text(), cssUrl, subset);
    if (!fontUrl) continue;
    const font = await fetch(fontUrl);
    if (!font.ok) continue;
    const bytes = new Uint8Array(await font.arrayBuffer());
    const ttf = /\.woff2(?:$|\?)/i.test(fontUrl) ? await decompressWoff2(bytes) : bytes;
    ensureDir(dir);
    writeFileSync(join(dir, variableFile(style)), ttf);
    return true;
  }
  return false;
}

// ---------------------------------------------------------------------------
// Resolving a book's fonts
// ---------------------------------------------------------------------------

/** What each family of the book needs: regular, bold and their italics
 *  (what the Sandbox loads for every family: settings inherit weights the
 *  config does not spell out, such as the headings' bold), and any other
 *  weight its settings name, the bold's included (`boldFontWeight`, #741). */
export function wantedVariants(book: Pick<Book, 'config' | 'chapters'>): Map<string, FontVariantUse[]> {
  const markdown = book.chapters.map((c) => c.markdown);
  const families = configFontFamilies(book.config, markdown);
  const usage = collectFontUsage(book.config, { markdown });
  const out = new Map<string, FontVariantUse[]>();
  for (const name of families) {
    // A feature family (#1237) is set from its base family's files: the
    // base family is looked for with the faces both are asked for.
    const family = baseFontFamily(name);
    const list = [...(out.get(family) ?? []), ...STANDARD_FONT_VARIANTS, ...(usage.get(name) ?? [])];
    const seen = new Set<string>();
    out.set(family, list.filter((v) => {
      const k = `${v.weight}|${v.style}`;
      if (seen.has(k)) return false;
      seen.add(k);
      return true;
    }));
  }
  return out;
}
