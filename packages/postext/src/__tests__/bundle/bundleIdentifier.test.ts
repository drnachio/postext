import { describe, expect, it } from 'vitest';
import { createBundle, openBundle } from '../../bundle/api.js';
import { isBundleManifest } from '../../bundle/manifest.js';

// #2414: a book declares its stable identifier once, in preset.json, and
// each language edition may give its own (its ISBN).

describe('bundle identifier', () => {
  it('is written by createBundle and read back by openBundle, per edition', async () => {
    const { bytes, manifest } = await createBundle({
      name: 'Rivers',
      identifier: 'urn:uuid:6a1f2c9e-3b4d-5e6f-8a7b-9c0d1e2f3a4b',
      locale: 'en',
      chapters: [{ markdown: '# One\n\nText.\n' }],
      localized: { es: { name: 'Ríos', identifier: 'urn:isbn:9788437604947', chapters: [{ markdown: '# Uno\n\nTexto.\n' }] }, fr: { name: 'Rivières' } },
      mtime: new Date(1980, 0, 1),
    });
    expect(manifest.identifier).toBe('urn:uuid:6a1f2c9e-3b4d-5e6f-8a7b-9c0d1e2f3a4b');
    expect(manifest.localized?.es?.identifier).toBe('urn:isbn:9788437604947');
    expect((await openBundle(bytes)).identifier).toBe('urn:uuid:6a1f2c9e-3b4d-5e6f-8a7b-9c0d1e2f3a4b');
    expect((await openBundle(bytes, { locale: 'es' })).identifier).toBe('urn:isbn:9788437604947');
    expect((await openBundle(bytes, { locale: 'fr' })).identifier).toBe('urn:uuid:6a1f2c9e-3b4d-5e6f-8a7b-9c0d1e2f3a4b');
  });

  it('is left out when none is given, and must be text', async () => {
    const { bytes, manifest } = await createBundle({ name: 'Plain', markdown: '# One\n' });
    expect('identifier' in manifest).toBe(false);
    expect((await openBundle(bytes)).identifier).toBeUndefined();
    expect(isBundleManifest({ ...manifest, identifier: 42 })).toBe(false);
  });
});
