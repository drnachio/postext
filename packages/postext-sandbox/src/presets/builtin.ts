import type { PostextConfig } from 'postext';
import { sampleBook } from '../book/chapterOps.js';
import { generateId } from '../storage/ids.js';
import { parseBundle } from './bundle.js';
import { guideLang, type GuideLang } from './guideLang.js';
import { coverThumbnailSvg } from './guideThumbnail.js';
import type { LoadedPreset, PresetProvider } from './types.js';
import { openBundleZip, type OpenedBundleZip } from './zip.js';
import { SANDBOX_VERSION } from '../version.js';

export const BUILTIN_PRESET_ID = 'postext-guide';

/** Where postext.dev serves the 12-language guide bundle, a path on its own
 *  origin: the site passes it as `guideBundleUrl`. */
export const DEFAULT_GUIDE_BUNDLE_URL = '/bundles/postext-guide.postext';

/** The guide bundle this release of the package ships
 *  (`assets/postext-guide.postext`), on the npm CDN: what a browser fetches
 *  when the host passes no `guideBundleUrl`, so a Sandbox in another app
 *  opens the guide without serving the file itself. */
export const PACKAGED_GUIDE_BUNDLE_URL = `https://cdn.jsdelivr.net/npm/postext-sandbox@${SANDBOX_VERSION}/assets/postext-guide.postext`;

/** The editions of the guide, as the tags its summary lists: the library
 *  row offers ES, CA, EN, ع, 简, 日, PT, FR, DE, IT, EL and RU (see
 *  `localeShortTag`), and a permalink names one with `lang=`. */
export const BUILTIN_PRESET_LOCALES = ['es', 'ca', 'en', 'ar', 'zh-Hans', 'ja', 'pt-BR', 'fr', 'de', 'it', 'el', 'ru'] as const;

/** Script-specific editions opened on purpose from another interface stay
 *  put rather than swapping back to the interface's language. */
const SCRIPT_EDITIONS = new Set<GuideLang>(['zh-Hans', 'ar', 'ja']);

/** Whether `locale` names one of the guide's script-specific editions
 *  (Simplified Chinese, Arabic, or Japanese). */
export function isScriptGuideEdition(locale: string | null | undefined): boolean {
  return Boolean(locale) && SCRIPT_EDITIONS.has(guideLang(locale!));
}

/** Whether an untouched copy of the built-in guide on screen gives way to
 *  the interface's edition when the Sandbox opens: `appliedLocale` is the
 *  edition currently loaded (from `presetApplied.locale`), `viewerLocale`
 *  the current interface language, and `previousViewer` the interface
 *  language of the last visit (null when unknown). Storage is shared across
 *  interface languages, so an untouched guide in another language follows
 *  the interface — save the Chinese, Arabic or Japanese guide opened on
 *  purpose from another interface, which stays. The Chinese, Arabic or
 *  Japanese interface's own guide (the last visit was in that language)
 *  follows the next interface like the others. */
export function pristineGuideFollowsViewer(
  appliedLocale: string | null | undefined,
  viewerLocale: string,
  previousViewer: string | null,
): boolean {
  if (!appliedLocale) return false;
  const edition = guideLang(appliedLocale);
  if (edition === guideLang(viewerLocale)) return false;
  if (SCRIPT_EDITIONS.has(edition)) {
    return previousViewer !== null && guideLang(previousViewer) === edition;
  }
  return true;
}

interface CachedGuideArchive {
  bytes: Uint8Array;
  archive: OpenedBundleZip;
  hash: string;
}

const archiveCache = new Map<string, Promise<CachedGuideArchive>>();

function isNodeRuntime(): boolean {
  const proc = (globalThis as { process?: { versions?: { node?: string } } }).process;
  return Boolean(proc?.versions?.node);
}

async function readGuideBytes(bundleUrl?: string): Promise<Uint8Array> {
  if (!bundleUrl && isNodeRuntime()) {
    // Dynamic specifiers keep browser bundlers (Next.js / Vite) from pulling
    // Node built-ins while allowing tests and Node callers to read the
    // packaged `.postext` asset directly from disk.
    const fsMod = 'node:fs/promises';
    const urlMod = 'node:url';
    const { readFile } = (await import(/* webpackIgnore: true */ /* @vite-ignore */ fsMod)) as {
      readFile: (path: string) => Promise<Uint8Array>;
    };
    const { fileURLToPath } = (await import(/* webpackIgnore: true */ /* @vite-ignore */ urlMod)) as {
      fileURLToPath: (url: URL) => string;
    };
    const assetPath = fileURLToPath(new URL('../../assets/postext-guide.postext', import.meta.url));
    const buf = await readFile(assetPath);
    return new Uint8Array(buf.buffer, buf.byteOffset, buf.byteLength);
  }
  const url = bundleUrl ?? PACKAGED_GUIDE_BUNDLE_URL;
  const res = await fetch(url);
  if (!res.ok) throw new Error(`Failed to fetch Postext guide bundle (${res.status} ${res.statusText}): ${url}`);
  return new Uint8Array(await res.arrayBuffer());
}

/** Load and unzip `postext-guide.postext` once per source URL, caching the
 *  opened archive in memory so switching between all 12 editions is instant. */
async function loadGuideArchive(bundleUrl?: string): Promise<CachedGuideArchive> {
  const key = bundleUrl ?? '__default__';
  let pending = archiveCache.get(key);
  if (!pending) {
    pending = readGuideBytes(bundleUrl)
      .then((bytes) => ({
        bytes,
        archive: openBundleZip(bytes),
        hash: hashBytes(bytes),
      }))
      .catch((err) => {
        archiveCache.delete(key);
        throw err;
      });
    archiveCache.set(key, pending);
  }
  return pending;
}

export interface BuiltinPresetOptions {
  /** URL of the single-file `.postext` guide bundle to fetch in the browser
   *  (defaults to `PACKAGED_GUIDE_BUNDLE_URL`). In Node/Vitest, omitting this
   *  reads the packaged `assets/postext-guide.postext` directly from disk. */
  bundleUrl?: string;
  /** Custom Markdown passed by a host app via `initialMarkdown`. */
  markdownOverride?: string;
  /** Custom configuration passed by a host app via `initialConfig`. */
  configOverride?: PostextConfig;
  name: string;
  description?: string;
}

/** The built-in preset: the 12-language Postext guide loaded directly from
 *  the single self-contained `postext-guide.postext` archive. */
export function createPostextGuidePreset(opts: BuiltinPresetOptions): PresetProvider {
  const summary = {
    id: BUILTIN_PRESET_ID,
    name: opts.name,
    description: opts.description,
    source: 'builtin' as const,
    available: true,
    locales: [...BUILTIN_PRESET_LOCALES],
    license: 'MIT',
    thumbnailUrl: `data:image/svg+xml;charset=utf-8,${encodeURIComponent(coverThumbnailSvg())}`,
  };

  let fingerprintValue: string | null = null;
  const fingerprint = async (): Promise<string | null> => {
    if (fingerprintValue === null) {
      const { hash } = await loadGuideArchive(opts.bundleUrl);
      const extra = opts.markdownOverride !== undefined || opts.configOverride !== undefined
        ? hashString(JSON.stringify([opts.markdownOverride ?? null, opts.configOverride ?? null]))
        : '';
      fingerprintValue = extra ? `builtin-${hashString(hash + extra)}` : `builtin-${hash}`;
    }
    return fingerprintValue;
  };

  return {
    summary,
    fingerprint,
    async load(locale: string): Promise<LoadedPreset> {
      const lang = guideLang(locale);
      const { archive } = await loadGuideArchive(opts.bundleUrl);
      const readFile = async (path: string): Promise<ArrayBuffer> => {
        const entry = archive.files.get(path);
        if (!entry) throw new Error(`Missing file in Postext guide bundle: ${path}`);
        return entry.buffer.slice(entry.byteOffset, entry.byteOffset + entry.byteLength) as ArrayBuffer;
      };
      const loaded = await parseBundle(archive.manifest, readFile, { locale: lang, summary });
      // A host config overrides Latin-script editions; editions set for their
      // own script/faces (Chinese, Arabic, Japanese, Greek, Russian) keep theirs.
      const ownDesign = lang === 'zh-Hans' || lang === 'ar' || lang === 'ja' || lang === 'el' || lang === 'ru';
      const config = opts.configOverride && !ownDesign ? opts.configOverride : loaded.config;
      if (opts.markdownOverride !== undefined) {
        const { chapters } = sampleBook(opts.markdownOverride, () => generateId('chapter'), opts.name);
        const { coverMarkdown: _drop, ...rest } = loaded;
        void _drop;
        return { ...rest, locale: lang, chapters, config };
      }
      return { ...loaded, locale: lang, config };
    },
  };
}

/** Load one edition of the built-in Postext guide directly from the single
 *  `postext-guide.postext` bundle. */
export function loadPostextGuide(locale = 'en', opts?: { bundleUrl?: string; name?: string }): Promise<LoadedPreset> {
  return createPostextGuidePreset({
    name: opts?.name ?? 'The Postext guide',
    bundleUrl: opts?.bundleUrl,
  }).load(locale);
}

/** FNV-1a over bytes, as 8 hex digits. */
function hashBytes(bytes: Uint8Array): string {
  let h = 0x811c9dc5;
  for (let i = 0; i < bytes.length; i++) {
    h ^= bytes[i]!;
    h = Math.imul(h, 0x01000193);
  }
  return (h >>> 0).toString(16).padStart(8, '0');
}

/** FNV-1a over UTF-16 code units, as 8 hex digits. */
function hashString(text: string): string {
  let h = 0x811c9dc5;
  for (let i = 0; i < text.length; i++) {
    h ^= text.charCodeAt(i);
    h = Math.imul(h, 0x01000193);
  }
  return (h >>> 0).toString(16).padStart(8, '0');
}
