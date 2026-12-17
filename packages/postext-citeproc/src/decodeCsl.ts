import { inflateSync } from 'fflate';

const textDecoder = new TextDecoder();

function decodeBase64(b64: string): Uint8Array {
  const bin = atob(b64);
  const bytes = new Uint8Array(bin.length);
  for (let i = 0; i < bin.length; i++) bytes[i] = bin.charCodeAt(i);
  return bytes;
}

/**
 * Exposes a single raw-DEFLATE + base64 stream of concatenated UTF-8 XML
 * documents (indexed by `[key, byteLength]` pairs) as a
 * `Readonly<Record<string, string>>` whose stream is inflated once on first
 * access and each entry decoded lazily and memoized in place.
 */
export function lazyXmlRecord(
  packed: string,
  entries: readonly (readonly [key: string, length: number])[],
): Readonly<Record<string, string>> {
  let inflated: Uint8Array | null = null;
  const getBuffer = (): Uint8Array => (inflated ??= inflateSync(decodeBase64(packed)));
  const target: Record<string, string> = {};
  let offset = 0;
  for (const [key, length] of entries) {
    const start = offset;
    const end = start + length;
    offset = end;
    Object.defineProperty(target, key, {
      enumerable: true,
      configurable: true,
      get() {
        const value = textDecoder.decode(getBuffer().subarray(start, end));
        Object.defineProperty(target, key, { value, enumerable: true, configurable: true, writable: false });
        return value;
      },
    });
  }
  return target;
}
