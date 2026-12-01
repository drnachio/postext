// The origin stamp of a `.postext` bundle (`origin.json`, at the root next
// to `preset.json`): which tool wrote the bundle, when, for which book, and
// the fingerprint of each chapter and resource as they left. The Sandbox
// writes one with every bundle it exports and shows where an update comes
// from; the fingerprints that decide what changed are taken from the text
// itself (./chapterHash), never from the stamp.

import enginePackage from 'postext/package.json' with { type: 'json' };
import { chapterHash, sha256Hex, sortedJson } from './chapterHash.js';

export const ORIGIN_FILE = 'origin.json';

/** The tool the Sandbox signs its bundles with. */
export const SANDBOX_TOOL = `Postext Sandbox ${enginePackage.version}`;

export interface BundleOrigin {
  version: 1;
  tool: string;
  /** Who exported it, when the tool knows. */
  by?: string;
  /** ISO 8601. */
  at: string;
  /** The manifest's `id`. */
  book: string;
  chapters: { file: string; title: string; sha256: string }[];
  resources: { id: string; sha256: string }[];
}

/** What of a manifest the stamp reads. */
interface ManifestLike {
  id?: unknown;
  chapters?: unknown;
  resources?: unknown;
}

const isRecord = (v: unknown): v is Record<string, unknown> => !!v && typeof v === 'object' && !Array.isArray(v);

/** Every chapter entry of a manifest, every language's in turn. */
function manifestChapters(manifest: ManifestLike): { file: string; title: string }[] {
  const lists = Array.isArray(manifest.chapters) ? [manifest.chapters] : isRecord(manifest.chapters) ? Object.values(manifest.chapters) : [];
  const out: { file: string; title: string }[] = [];
  for (const list of lists) {
    if (!Array.isArray(list)) continue;
    for (const c of list) if (isRecord(c) && typeof c.file === 'string') out.push({ file: c.file, title: typeof c.title === 'string' ? c.title : '' });
  }
  return out;
}

/**
 * The stamp of a bundle about to be zipped (`files`: path → bytes, with
 * `preset.json`). A chapter is fingerprinted from its file; a resource from
 * its file's bytes, or, without one (a table), from its manifest entry.
 */
export async function buildOrigin(
  files: Readonly<Record<string, Uint8Array>>,
  manifest: ManifestLike,
  opts: { tool?: string; by?: string; at?: Date } = {},
): Promise<BundleOrigin> {
  const decoder = new TextDecoder();
  const chapters: BundleOrigin['chapters'] = [];
  for (const c of manifestChapters(manifest)) {
    const bytes = files[c.file];
    if (bytes) chapters.push({ file: c.file, title: c.title, sha256: await chapterHash(decoder.decode(bytes)) });
  }
  const resources: BundleOrigin['resources'] = [];
  for (const r of Array.isArray(manifest.resources) ? manifest.resources : []) {
    if (!isRecord(r) || typeof r.id !== 'string') continue;
    const bytes = typeof r.file === 'string' ? files[r.file] : undefined;
    resources.push({ id: r.id, sha256: await sha256Hex(bytes ?? new TextEncoder().encode(sortedJson(r))) });
  }
  return {
    version: 1,
    tool: opts.tool ?? SANDBOX_TOOL,
    ...(opts.by ? { by: opts.by } : {}),
    at: (opts.at ?? new Date()).toISOString().replace(/\.\d{3}Z$/, 'Z'),
    book: typeof manifest.id === 'string' ? manifest.id : '',
    chapters,
    resources,
  };
}

/** Add the stamp to a bundle's files (in place). */
export async function stampBundle(files: Record<string, Uint8Array>, manifest: ManifestLike, opts?: Parameters<typeof buildOrigin>[2]): Promise<void> {
  const origin = await buildOrigin(files, manifest, opts);
  files[ORIGIN_FILE] = new TextEncoder().encode(`${JSON.stringify(origin, null, 2)}\n`);
}

/** Where a bundle says it comes from, as the update dialog shows it. */
export interface OriginNote {
  tool: string;
  by?: string;
  at?: Date;
  /** The fingerprints of the chapters the tool says it sent unchanged:
   *  the same text it sent the last time (`previousSha256` equal to
   *  `sha256`). Nothing new comes in those, whatever the book's base says:
   *  the book may have moved on (a correction made here and saved) while
   *  the source stayed where it was. */
  steady?: ReadonlySet<string>;
}

/** Read a stamp's file. Anything unreadable, or without a tool, is none. */
export function parseOrigin(bytes: Uint8Array | ArrayBuffer | null | undefined): OriginNote | undefined {
  if (!bytes) return undefined;
  let raw: unknown;
  try {
    raw = JSON.parse(new TextDecoder().decode(bytes));
  } catch {
    return undefined;
  }
  if (!isRecord(raw) || typeof raw.tool !== 'string' || !raw.tool.trim()) return undefined;
  const at = typeof raw.at === 'string' ? new Date(raw.at) : undefined;
  const steady = new Set(
    (Array.isArray(raw.chapters) ? raw.chapters : [])
      .filter((c): c is { sha256: string; previousSha256: string } => isRecord(c) && typeof c.sha256 === 'string' && c.sha256 === c.previousSha256)
      .map((c) => c.sha256),
  );
  return {
    tool: raw.tool.trim(),
    ...(steady.size > 0 ? { steady } : {}),
    ...(typeof raw.by === 'string' && raw.by.trim() ? { by: raw.by.trim() } : {}),
    ...(at && !Number.isNaN(at.getTime()) ? { at } : {}),
  };
}
