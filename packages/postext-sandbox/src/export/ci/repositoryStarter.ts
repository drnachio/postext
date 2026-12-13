// A repository starter (#1963): a .zip with the book unpacked in `book/`
// (the files of its `.postext`, laid out as `postext unpack` writes them),
// the CI workflow at its path and a README with the local commands and the
// book's typefaces.

import { zipSync, strToU8, type Zippable } from 'fflate';
import { baseFontFamily, configFontFamilies, type PostextConfig } from 'postext';
import type { BundleManifestV2 } from 'postext/bundle';
import { isSystemFontFamily } from '../../controls/fonts/systemFonts.js';
import { ciWorkflow, type CiWorkflowOptions } from './ciWorkflow.js';
import { repositoryReadme, type StarterFont } from './repositoryReadme.js';

type StarterManifest = Pick<BundleManifestV2, 'config' | 'fonts' | 'localized'>;

/** Every family the book sets text in, in each of its editions, and where
 *  postext takes it from: the bundle's own files, the system, or Google
 *  Fonts. `files` are the bundle's (its chapters name faces too). */
export function starterFonts(manifest: StarterManifest, files: Readonly<Record<string, Uint8Array>>): StarterFont[] {
  const decoder = new TextDecoder();
  const texts = Object.entries(files).filter(([path]) => /\.md$/i.test(path)).map(([, bytes]) => decoder.decode(bytes));
  const base = (manifest.config ?? {}) as PostextConfig;
  const configs: PostextConfig[] = [base, ...Object.values(manifest.localized ?? {}).flatMap((o) => (o.config ? [{ ...base, ...o.config } as PostextConfig] : []))];
  const bundled = new Set((manifest.fonts ?? []).map((f) => f.name));
  const families = new Set<string>();
  for (const config of configs) for (const f of configFontFamilies(config, texts)) families.add(baseFontFamily(f));
  return [...families]
    .sort((a, b) => a.localeCompare(b))
    .map((family) => ({ family, source: bundled.has(family) ? 'bundled' : isSystemFontFamily(family) ? 'system' : 'google' }));
}

export interface RepositoryStarterInput {
  /** The bundle's files, path → bytes, as `buildBundleFiles` gives them. */
  files: Readonly<Record<string, Uint8Array>>;
  manifest: StarterManifest;
  name: string;
  options: CiWorkflowOptions;
}

/** The starter's files, path → bytes (zipped by {@link repositoryStarter}). */
export function repositoryStarterFiles({ files, manifest, name, options }: RepositoryStarterInput): Record<string, Uint8Array> {
  const book = (options.book ?? 'book/').replace(/\/?$/, '/');
  const out: Record<string, Uint8Array> = {};
  // `postext unpack` writes each file of the archive under the folder, by
  // its path; a path that climbs out is left behind.
  for (const [path, bytes] of Object.entries(files)) {
    if (path.split('/').includes('..')) continue;
    out[book + path] = bytes;
  }
  const workflow = ciWorkflow({ ...options, book });
  out[workflow.path] = strToU8(workflow.text);
  out['README.md'] = strToU8(repositoryReadme({ ...options, book, name, fonts: starterFonts(manifest, files) }));
  out['.gitignore'] = strToU8('out/\nsite/\npublic/\n.postext-cache/\npostext-diff/\n');
  return out;
}

/** The starter as a .zip. */
export function repositoryStarter(input: RepositoryStarterInput): Uint8Array {
  const files = repositoryStarterFiles(input);
  const zippable: Zippable = {};
  for (const [path, bytes] of Object.entries(files)) zippable[path] = bytes;
  return zipSync(zippable, { level: 6 });
}
