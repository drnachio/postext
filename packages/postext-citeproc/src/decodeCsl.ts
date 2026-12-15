import { inflateSync } from 'fflate';

function inflateText(b64: string): string {
  const bin = atob(b64);
  const bytes = new Uint8Array(bin.length);
  for (let i = 0; i < bin.length; i++) bytes[i] = bin.charCodeAt(i);
  return new TextDecoder().decode(inflateSync(bytes));
}

/**
 * Exposes a map of raw-DEFLATE + base64 XML strings as a `Readonly<Record<string, string>>`
 * whose entries are inflated lazily on first access and memoized in place.
 */
export function lazyXmlRecord(packed: Readonly<Record<string, string>>): Readonly<Record<string, string>> {
  const target: Record<string, string> = {};
  for (const key of Object.keys(packed)) {
    const b64 = packed[key]!;
    Object.defineProperty(target, key, {
      enumerable: true,
      configurable: true,
      get() {
        const value = inflateText(b64);
        Object.defineProperty(target, key, { value, enumerable: true, configurable: true, writable: false });
        return value;
      },
    });
  }
  return target;
}
