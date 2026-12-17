import { inflateSync, strFromU8 } from 'fflate';
import type { SandboxLabels } from '../types/labels.js';
import { DEFAULT_LABELS } from '../types/defaultLabels.js';

let sortedKeys: string[] | undefined;

function base64ToBytes(b64: string): Uint8Array {
  const bin = atob(b64);
  const out = new Uint8Array(bin.length);
  for (let i = 0; i < bin.length; i++) out[i] = bin.charCodeAt(i);
  return out;
}

/**
 * Inflates a raw-DEFLATE + base64 NUL-separated list of translated label values
 * ordered by `Object.keys(DEFAULT_LABELS).sort()`, returning a full
 * `SandboxLabels` object.
 */
export function decodeLocale(data: string): SandboxLabels {
  const keys = (sortedKeys ??= Object.keys(DEFAULT_LABELS).sort());
  const values = strFromU8(inflateSync(base64ToBytes(data))).split('\0');
  if (values.length !== keys.length) {
    throw new Error(`decodeLocale: expected ${keys.length} labels, got ${values.length}`);
  }
  const out: Record<string, string> = {};
  for (let i = 0; i < keys.length; i++) out[keys[i]!] = values[i]!;
  return out as unknown as SandboxLabels;
}
