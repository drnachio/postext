// The weight of a written EPUB (#1882): every file of the archive as it
// is stored, the heaviest first, totals by kind, and the delivery fee a
// Kindle store keeps for a file of that size.

import { estimateEpubDelivery, resolveEpubDeliveryConfig, type EpubDeliveryConfig } from 'postext';
import type { EpubFileKind, EpubWeightEntry, EpubWeightReport } from '../types.js';
import type { EpubImageChange } from './images.js';

const KIND_BY_EXT: Readonly<Record<string, EpubFileKind>> = {
  jpg: 'image', jpeg: 'image', png: 'image', gif: 'image', webp: 'image', svg: 'image',
  woff: 'font', woff2: 'font', ttf: 'font', otf: 'font',
  mp4: 'video', webm: 'video', ogv: 'video', mov: 'video',
  xhtml: 'text', html: 'text', ncx: 'text', opf: 'text', xml: 'text',
  css: 'style', js: 'script',
};

/** What a file of the archive is, by its name. */
export function epubFileKind(path: string): EpubFileKind {
  const ext = /\.([a-z0-9]+)$/i.exec(path)?.[1]?.toLowerCase() ?? '';
  return KIND_BY_EXT[ext] ?? 'other';
}

const u16 = (b: Uint8Array, at: number): number => b[at]! | (b[at + 1]! << 8);
const u32 = (b: Uint8Array, at: number): number => (b[at]! | (b[at + 1]! << 8) | (b[at + 2]! << 16) | (b[at + 3]! << 24)) >>> 0;

/** The files of a zip, read from its central directory: name, stored
 *  (compressed) size and size once unpacked. Empty when `bytes` is not a
 *  zip this reader understands. */
export function zipEntries(bytes: Uint8Array): EpubWeightEntry[] {
  // The end-of-central-directory record: 22 bytes plus a comment of up to
  // 64 KiB, at the end of the file.
  let eocd = -1;
  for (let i = bytes.length - 22; i >= Math.max(0, bytes.length - 22 - 0xffff); i--) {
    if (u32(bytes, i) === 0x06054b50) {
      eocd = i;
      break;
    }
  }
  if (eocd < 0) return [];
  const count = u16(bytes, eocd + 10);
  let at = u32(bytes, eocd + 16);
  const out: EpubWeightEntry[] = [];
  const dec = new TextDecoder();
  for (let n = 0; n < count && at + 46 <= bytes.length; n++) {
    if (u32(bytes, at) !== 0x02014b50) break;
    const stored = u32(bytes, at + 20);
    const size = u32(bytes, at + 24);
    const nameLen = u16(bytes, at + 28);
    const extraLen = u16(bytes, at + 30);
    const commentLen = u16(bytes, at + 32);
    const path = dec.decode(bytes.subarray(at + 46, at + 46 + nameLen));
    if (!path.endsWith('/')) out.push({ path, bytes: stored, size, kind: epubFileKind(path) });
    at += 46 + nameLen + extraLen + commentLen;
  }
  return out;
}

/** The weight report of an EPUB's bytes: its files by stored size (the
 *  heaviest first, `heaviest` of them), totals by kind, the pictures the
 *  writer made lighter, and the store's delivery fee. */
export function epubWeightReport(
  bytes: Uint8Array,
  delivery?: EpubDeliveryConfig,
  changes: readonly EpubImageChange[] = [],
): EpubWeightReport {
  const d = resolveEpubDeliveryConfig(delivery);
  const files = zipEntries(bytes).sort((a, b) => b.bytes - a.bytes || a.path.localeCompare(b.path));
  const byKind: Record<EpubFileKind, number> = { image: 0, font: 0, text: 0, style: 0, script: 0, video: 0, other: 0 };
  for (const f of files) byKind[f.kind] += f.bytes;
  const estimate = estimateEpubDelivery(bytes.length, d);
  return {
    totalBytes: bytes.length,
    fileCount: files.length,
    heaviest: files.slice(0, d.heaviest),
    byKind,
    images: {
      changed: changes.length,
      converted: changes.filter((c) => c.fromType !== c.toType).length,
      savedBytes: changes.reduce((s, c) => s + (c.before - c.after), 0),
      changes: [...changes],
    },
    delivery: estimate,
    overLimit: d.warnAboveMb > 0 && estimate.megabytes > d.warnAboveMb,
  };
}
